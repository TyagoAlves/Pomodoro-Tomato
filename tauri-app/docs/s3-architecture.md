<!--
  Copyright (c) 2025-2026 Nishant Mishra & Pomodoro-Tomato contributors
  This file is part of Tomato - a minimalist pomodoro timer.
  Licensed under the GNU General Public License v3.0 or later (GPL-3.0-or-later).
-->

# Arquitetura Técnica — Fase S3 (Motor Pomodoro em Rust, SQLite e Áudio)

**Branch:** `PomodoroTauri`  
**Base consolidada:** `c5fc654` (S1 + S2) · `0006897` (S3.1 aprovada e consolidada em commit local; sem push, merge, tag ou release)  
**Diretório isolado:** `tauri-app/` (módulos Kotlin `androidApp/`, `desktopApp/` e `shared/` permanecem intactos)  
**Progresso S3:** `S3.1` **APROVADA (`0006897`)** · `S3.2` **AUTORIZADA** · `S3.3–S3.7` bloqueadas

---

## 1. Decisões Arquiteturais Obrigatórias

### A. Autoridade Temporal (Rust como Fonte Única da Verdade)
- O backend Rust detém **100% da autoridade** sobre o relógio, a máquina de estados Pomodoro, a persistência SQLite e o áudio.
- O frontend React (janela `main` e futura janela `widget` da S4) atua exclusivamente como **camada reativa**: envia comandos via `invoke` e renderiza snapshots recebidos por eventos Tauri (`timer:state`).
- **Referência temporal monotônica**: enquanto o timer está `Running`, o tempo restante **nunca** é decrementado por um contador de ticks. Ele é sempre derivado de `std::time::Instant`:
  ```rust
  remaining_ms = base_remaining_ms.saturating_sub(started_at.elapsed().as_millis() as u64)
  ```
- **Pause / Resume sem acúmulo indevido**:
  - Ao pausar (`Running → Paused`): congela `base_remaining_ms = current_remaining_ms()`, limpa `started_at = None`, e acumula apenas o delta real decorrido desde o último checkpoint (`delta_ms`) sem nunca somar tempo pausado.
  - Ao retomar (`Paused → Running`): define novo `started_at = Some(Instant::now())` mantendo o `base_remaining_ms` congelado.

### B. Motor Único no Tokio (Zero Tarefas Concorrentes Duplicadas)
- O motor opera como **uma única tarefa/ator autoritativa** no runtime Tokio (ou `Mutex<PomodoroEngine>` acoplado a um único loop de tick controlado por `tokio::sync::watch` / `mpsc::Sender<EngineCommand>`).
- Nenhuma chamada de `toggle_timer`, `reset_timer` ou `skip_timer` instancia uma nova task de contagem. Um único loop permanente acorda apenas quando `status == Running` (usando `tokio::select!` entre `cmd_rx.recv()` e `sleep_until` / `interval(250ms)`), eliminando condições de corrida e ticks duplicados.
- Cada snapshot emitido carrega um `revision: u64` monotonicamente crescente no Rust, **serializado como string decimal** na fronteira JSON/IPC (`revision: string` no TypeScript, comparado via `BigInt`), eliminando qualquer risco de perda de precisão acima de `Number.MAX_SAFE_INTEGER` ($2^{53} - 1$) e garantindo que múltiplas janelas (`main` e futura `widget`) nunca exibam estados fora de ordem.

### C. Separação Transacional entre `timer_snapshot` e `stat` (e Política de Checkpoints)
- **`stat`** registra exclusivamente **tempo efetivamente trabalhado/descansado** em transações SQLite atômicas.
- **`timer_snapshot`** registra exclusivamente **estado operacional de continuidade** do cronômetro (nunca é interpretado como sessão concluída).
- **Garantia de durabilidade e perda máxima explícita**:
  - O motor rastreia `unflushed_elapsed_ms`. A cada **pausa, skip, conclusão de intervalo, fechamento normal ou checkpoint periódico de 60 segundos**, o backend soma `unflushed_elapsed_ms` em `stat`, zera `unflushed_elapsed_ms = 0` e atualiza `timer_snapshot` na **mesma transação SQLite**.
  - Em fechamento normal, pausa, skip ou conclusão: **perda = 0 ms**.
  - Em encerramento abrupto (crash/queda de energia) entre dois checkpoints: **perda máxima explicitamente aceita de até 60 segundos** de atividade ainda não persistida, com garantia estrita de **zero dupla contagem**.

### D. Política Explícita de Recuperação Após Reinicialização (Sem Avanço Duplo)
Como `std::time::Instant` não sobrevive ao encerramento do processo, a recuperação utiliza o `timer_snapshot` persistido em SQLite (com `saved_at_utc` em RFC3339).

**Invariante de expiração (`AlarmRinging`) para impedir avanço duplo:**
Quando um intervalo chega a `remaining_ms == 0`, o motor executa atomicamente: (1) flush final de `unflushed_elapsed_ms` em `stat`; (2) **avanço único do ciclo** para o próximo intervalo (`mode`, `current_focus_count`, `remaining_ms = next_total_ms`, preservando `topic_id`); e (3) marca `status = AlarmRinging` gravando esse estado já avançado em `timer_snapshot`. Assim, `stop_alarm` **nunca** avança o ciclo novamente — apenas desliga o áudio e transita `AlarmRinging → Idle` (ou `Running` se `autostart_next_session == true`).

| Cenário | Comportamento ao reabrir o aplicativo | Garantia |
| :--- | :--- | :--- |
| **1. Fechamento normal em `Idle`** | `timer_snapshot` está vazio; inicia limpo em `Idle` (`Tomato`) com o tópico ativo e preferências restauradas. | Nenhuma sessão em andamento. |
| **2. Fechamento normal ou inesperado durante `Running` (Foco ou Pausa)** | Restaura a sessão em **`Paused`** com o `remaining_ms` do último checkpoint (`timer_snapshot`), preservando `mode`, `topic_id` e `current_focus_count`. **Não** desconta o tempo offline. | Evita sessões fantasma e alarme surpresa; perda máxima de 60s em crash abrupto; zero dupla contagem em `stat`. |
| **3. Reinicialização durante `Paused`** | Restaura exatamente em **`Paused`** com o mesmo `remaining_ms`, `mode`, `topic_id` e `current_focus_count`. | Continuidade exata sem perda de tempo. |
| **4. Reinicialização durante `AlarmRinging`** | Lê `timer_snapshot` (que **já** contém o próximo `mode`, `current_focus_count`, `topic_id` e `remaining_ms = total_ms` gravados na expiração), limpa o estado de alarme (`alarm_ringing = false`) e inicia em **`Idle`**. | Preserva a sequência exata do ciclo sem disparar alarme antigo e **sem nunca avançar a sessão duas vezes**. |

### E. Concorrência SQLite (`rusqlite`) vs Tokio
- Como `rusqlite` é síncrono, **nenhuma operação de banco será executada diretamente nas worker threads do executor assíncrono Tokio**.
- A persistência operará em um **ator/thread dedicado do sistema operacional** (`std::thread::spawn`) dono exclusivo da `rusqlite::Connection`, recebendo requisições tipadas via `tokio::sync::mpsc` e devolvendo respostas via `tokio::sync::oneshot`.
- Benefícios: serialização natural de transações SQLite sem contenção de locks, zero bloqueio do runtime Tokio e encapsulamento limpo de transações compostas (`stat` + `timer_snapshot`).

---

## 2. Estrutura de Módulos Planejada (`tauri-app/src-tauri/src/`)

```text
src-tauri/src/
├── main.rs
├── lib.rs                 # Builder Tauri, gerenciamento de State, registro de comandos
├── windows.rs             # Catálogo multi-janela (S1, evoluirá na S4)
├── engine/
│   ├── mod.rs             # Ator único Tokio (mpsc + select!), ciclo de vida e broadcast de eventos
│   ├── state.rs           # Máquina de estados pura (testável sem Tokio/Tauri) + Instant
│   └── types.rs           # TimerSnapshot (com revision), TimerMode, TimerStatus, UndoSnapshot
├── db/
│   ├── mod.rs             # Conexão SQLite (WAL + FK ON + busy_timeout), app_data_dir
│   ├── migrations.rs      # Migrações versionadas (schema_migrations)
│   ├── topics_repo.rs     # CRUD de tópicos + proteção do tópico Default (id=1)
│   ├── stats_repo.rs      # Acúmulo transacional por quadrante + consultas agregadas
│   ├── settings_repo.rs   # Preferências tipadas + Reset Data transacional + Backup/Restore
│   └── snapshot_repo.rs   # Leitura/gravação transacional de timer_snapshot
└── audio/
    ├── mod.rs             # Thread dedicada (rodio) + volume + stop + auto-stop 60s
    └── assets.rs          # Timbres embutidos (Soft Chime, Marimba, Classic Bell, Digital Pulse)
```

---

## 3. Schema SQLite e Migrações (S3.2)

- **Driver**: `rusqlite` com feature `bundled` (zero dependência de DLL externa no Windows; testes determinísticos em memória com `Connection::open_in_memory()`).
- **Localização**: `app.path().app_data_dir()/tomato.db`.
- **Sequência obrigatória de abertura (preservando bancos de versão futura sem modificá-los)**:
  1. Abrir `Connection`.
  2. Configurar `PRAGMA foreign_keys = ON;` e `PRAGMA busy_timeout = 5000;` (somente estado da conexão, sem escrita no arquivo).
  3. Verificar `schema_migrations` (se existir) e rejeitar imediatamente se `MAX(version) > CURRENT_SCHEMA_VERSION` (`Err("Unsupported database schema version ...")`).
  4. Configurar `PRAGMA journal_mode = WAL;` fora de transação *(somente para bancos em arquivo; bancos `:memory:` de teste não exigem WAL)*.
  5. Executar migrações pendentes em transações individuais.

```sql
CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS topic (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL COLLATE NOCASE UNIQUE,
  color_hex TEXT NOT NULL DEFAULT '#4C662B',
  shape TEXT NOT NULL DEFAULT 'COOKIE_7_SIDED',
  focus_time_ms INTEGER NOT NULL DEFAULT 1500000,
  short_break_time_ms INTEGER NOT NULL DEFAULT 300000,
  long_break_time_ms INTEGER NOT NULL DEFAULT 900000,
  session_length INTEGER NOT NULL DEFAULT 4,
  autostart_next_session INTEGER NOT NULL DEFAULT 0,
  dnd_enabled INTEGER NOT NULL DEFAULT 0
);

INSERT OR IGNORE INTO topic (id, name) VALUES (1, 'Default');

-- Proteção em nível de banco contra exclusão do tópico Default (id = 1)
CREATE TRIGGER IF NOT EXISTS prevent_delete_default_topic
BEFORE DELETE ON topic
WHEN OLD.id = 1
BEGIN
  SELECT RAISE(ABORT, 'Default topic (id=1) cannot be deleted');
END;

-- Alinhada a Stat.kt: 4 quadrantes do dia + break_time_ms
CREATE TABLE IF NOT EXISTS stat (
  date TEXT NOT NULL,            -- YYYY-MM-DD (local, derivado de ended_at_utc do flush)
  topic_id INTEGER NOT NULL,
  focus_time_q1_ms INTEGER NOT NULL DEFAULT 0, -- 06:00 - 12:00 (Morning)
  focus_time_q2_ms INTEGER NOT NULL DEFAULT 0, -- 12:00 - 18:00 (Afternoon)
  focus_time_q3_ms INTEGER NOT NULL DEFAULT 0, -- 18:00 - 00:00 (Evening)
  focus_time_q4_ms INTEGER NOT NULL DEFAULT 0, -- 00:00 - 06:00 (Night)
  break_time_ms INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (date, topic_id),
  FOREIGN KEY (topic_id) REFERENCES topic(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_stat_topic_id ON stat(topic_id);

CREATE TABLE IF NOT EXISTS preferences (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- Continuidade operacional (nunca confundida com sessão concluída)
CREATE TABLE IF NOT EXISTS timer_snapshot (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  schema_version INTEGER NOT NULL DEFAULT 1,
  topic_id INTEGER NOT NULL,
  mode TEXT NOT NULL,            -- focus | short_break | long_break
  status TEXT NOT NULL,          -- paused | running | alarm_ringing
  remaining_ms INTEGER NOT NULL,
  total_ms INTEGER NOT NULL,
  current_focus_count INTEGER NOT NULL,
  total_focus_count INTEGER NOT NULL,
  saved_at_utc TEXT NOT NULL,    -- RFC3339 UTC
  FOREIGN KEY (topic_id) REFERENCES topic(id) ON DELETE RESTRICT
);

-- Registro de idempotência exactly-once com validação explícita de payload/slices e retenção por boot_id
-- Serialização canônica de `slices_canonical`:
--   1. Ordenação estável por `(date ASC, bucket_order ASC)` onde `q1 < q2 < q3 < q4 < break`.
--   2. Formato determinístico `YYYY-MM-DD:<bucket>:<elapsed_ms_inteiro>` separado por `;` (sem campos opcionais).
--   3. Validação de conflito compara `(boot_id, topic_id, mode, elapsed_ms, ended_at_utc, utc_offset_seconds, classifier_version, slices_canonical)` — incluindo mutações isoladas em `classifier_version` e `slices_canonical`.
CREATE TABLE IF NOT EXISTS applied_flush (
  flush_id TEXT PRIMARY KEY,
  boot_id TEXT NOT NULL,
  topic_id INTEGER NOT NULL,
  mode TEXT NOT NULL,
  elapsed_ms INTEGER NOT NULL,
  ended_at_utc TEXT NOT NULL,          -- RFC3339 UTC imutável da criação do delta
  utc_offset_seconds INTEGER NOT NULL, -- Offset final congelado na criação do delta
  classifier_version INTEGER NOT NULL DEFAULT 1, -- Versão do algoritmo de divisão temporal
  slices_canonical TEXT NOT NULL,      -- Representação canônica imutável das fatias (date:bucket:ms)
  applied_at_utc TEXT NOT NULL         -- RFC3339 UTC
);
```
CREATE TABLE IF NOT EXISTS widget_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  x INTEGER,
  y INTEGER,
  monitor_id TEXT,
  width INTEGER NOT NULL DEFAULT 280,
  height INTEGER NOT NULL DEFAULT 140,
  size_preset TEXT NOT NULL DEFAULT 'medium',
  position_preset TEXT NOT NULL DEFAULT 'top_right',
  always_on_top INTEGER NOT NULL DEFAULT 1,
  click_through INTEGER NOT NULL DEFAULT 1,
  mode TEXT NOT NULL DEFAULT 'presentation',
  visible INTEGER NOT NULL DEFAULT 0
);
```

---

## 4. Persistência, Estatísticas e Áudio (S3.3 – S3.5)

- **Configurações e Tópicos (S3.3)**:
  - Proteção no backend contra exclusão do tópico `Default (id = 1)`.
  - Excluir o tópico ativo faz fallback automático para `id = 1` e reinicia o motor se estiver em `Idle`.
  - **Backup**: `VACUUM INTO` gerando snapshot íntegro mesmo em modo WAL.
  - **Restore**: valida `PRAGMA integrity_check` e presença das tabelas antes de substituir o banco ativo.
  - **Reset Data**: transação única limpando `stat`, `preferences`, `timer_snapshot` e tópicos `id != 1`, preservando `Default`.
- **Estatísticas Reais (S3.4)**:
  - `flush_elapsed` atômico a cada pausa, skip, conclusão de intervalo e checkpoint de 60s.
  - Consultas agregadas (`Today`, `Last week`, `Last month`, `Last year`, `Focus breakdown` 4 quadrantes, `Heatmap`, `Lifetime`) substituindo `src/screens/stats/sampleData.ts` sem alterar a UI da S2.3.
- **Áudio e Notificações (S3.5)**:
  - Thread dedicada usando `rodio` (evitando bloquear a thread da UI ou o runtime Tokio).
  - 4 timbres embutidos (`Soft Chime`, `Marimba`, `Classic Bell`, `Digital Pulse`), ganho proporcional a `alarm_volume`, comando de preview em `Settings → Alarm`, parada imediata (`stop_alarm`) e auto-stop após 60s (espelhando `DesktopTimerHelper.kt`).
  - Notificações desktop opcionais via `tauri-plugin-notification` respeitando `do_not_disturb`.

---

## 5. Contratos IPC e Sincronização de Janelas (S3.6)

### Comandos (`invoke`)
| Grupo | Comandos |
| :--- | :--- |
| **Timer** | `get_timer_state`, `toggle_timer`, `reset_timer`, `undo_reset`, `skip_timer`, `stop_alarm`, `set_active_topic` |
| **Tópicos** | `list_topics`, `create_topic`, `update_topic`, `delete_topic` |
| **Estatísticas** | `get_stats_summary`, `get_stats_period(period)` |
| **Configurações** | `get_settings`, `update_settings(patch)`, `reset_all_data`, `export_backup`, `import_backup` |
| **Áudio** | `preview_alarm_sound(sound, volume)`, `stop_alarm_preview` |
| **S1 (preservados)** | `get_app_metadata`, `get_window_blueprints`, `get_open_windows` |

### Eventos (`emit` / `listen`)
- `timer:state` — payload `TimerSnapshot` completo:
  ```ts
  interface TimerSnapshot {
    revision: string; // u64 decimal string, comparado via BigInt(revision)
    mode: "focus" | "short_break" | "long_break";
    status: "idle" | "running" | "paused" | "alarm_ringing";
    remainingMs: number;
    totalMs: number;
    progress: number;
    currentFocusCount: number;
    totalFocusCount: number;
    topicId: number;
    alarmRinging: boolean;
    canUndoReset: boolean;
  }
  ```
- `stats:updated` — notifica todas as janelas quando `stat` é atualizado ou resetado.
- `settings:updated` — notifica todas as janelas quando preferências ou tópicos mudam.

### Isolamento no Frontend
- Hook/serviço dedicado `src/hooks/usePomodoroEngine.ts` centralizando `invoke` + `listen` (ignorando eventos cujo `BigInt(next.revision) <= BigInt(current.revision)`) e mantendo fallback limpo para Vitest/jsdom.

---

## 6. Ordem Sequencial de Implementação e Testes (S3.1 – S3.7)

1. **S3.1 — Motor Pomodoro Rust (sem SQLite, sem áudio, sem alterar UI S2)**: máquina de estados pura + `Instant` + ator único Tokio + Pause/Resume/Reset/Skip/Undo + **interface abstrata `EnginePersistence`** (com adaptador `NoopPersistence` / `InMemoryPersistence`) + testes determinísticos.
2. **S3.2 — SQLite**: schema, migrações versionadas, ator/thread dedicado de persistência (`rusqlite` bundled), adaptador concreto de `EnginePersistence` e testes de integridade em `:memory:`.
3. **S3.3–S3.4 — Persistência e Estatísticas**: conectar `SqliteEnginePersistence` ao motor, configurações, tópicos, flush transacional de sessões, `timer_snapshot` e consultas históricas.
4. **S3.5 — Áudio**: `rodio` em thread dedicada, 4 timbres, volume, preview e auto-stop 60s.
5. **S3.6–S3.7 — Integração e Testes Finais**: `usePomodoroEngine.ts`, substituição dos mocks da S2 sem alterar o visual, testes de recuperação dos 4 cenários de reinicialização e validação no binário Windows (`tomato-tauri.exe`).
