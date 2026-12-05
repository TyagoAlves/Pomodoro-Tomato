# 🍅 Pomodoro-Tomato

**Um aplicativo Pomodoro multiplataforma, com foco em produtividade, simplicidade e evolução contínua.**

O Pomodoro-Tomato é um projeto de código aberto baseado no Tomato, originalmente desenvolvido com Kotlin Multiplatform. Seu objetivo é oferecer uma experiência de produtividade agradável e consistente, combinando gerenciamento de sessões de foco, interface moderna e evolução da arquitetura multiplataforma.

O projeto também explora uma nova direção para desktop, com uma implementação baseada em **Rust, Tauri e TypeScript**, buscando uma aplicação nativa, eficiente e extensível.

> Este repositório é um fork do projeto original [nsh07/Tomato](https://github.com/nsh07/Tomato). As evoluções próprias são desenvolvidas e documentadas separadamente.

---

## 📸 Visão geral

<!-- Adicione aqui screenshots reais do aplicativo.
Exemplo:
![Pomodoro-Tomato](docs/images/preview.png)
-->

A proposta visual preserva a identidade minimalista do Tomato, com uma interface moderna baseada nos princípios do Material Design 3.

---

## ✨ Funcionalidades

### ⏱️ Produtividade

- Temporizador baseado na técnica Pomodoro.
- Ciclos de foco e intervalos.
- Configuração dos períodos de trabalho e descanso.
- Acompanhamento das sessões de produtividade.
- Estatísticas para acompanhamento do tempo dedicado às atividades.

### 🎨 Experiência de uso

- Interface moderna inspirada no Material Design 3.
- Experiência visual consistente.
- Preferências personalizáveis.
- Internacionalização da interface na evolução desktop.

### 🖥️ Evolução para desktop

A implementação desktop explora uma arquitetura baseada em:

- **Rust:** núcleo de lógica e integração com o sistema.
- **Tauri:** comunicação entre a aplicação web e os recursos nativos.
- **TypeScript:** interface e camada de interação.
- **SQLite:** persistência local de dados e preferências.

A evolução também contempla uma janela de widget independente e sincronização de preferências entre componentes da aplicação.

---

## 🏗️ Arquitetura e tecnologias

O projeto possui duas linhas tecnológicas que devem ser consideradas separadamente.

| Camada | Tecnologia | Finalidade |
|---|---|---|
| Aplicação original | Kotlin Multiplatform | Base multiplataforma do Tomato |
| Interface desktop | TypeScript | Interface e interação |
| Backend desktop | Rust | Lógica e integração nativa |
| Runtime desktop | Tauri | Aplicação desktop |
| Persistência desktop | SQLite | Armazenamento local |

### Visão conceitual da arquitetura desktop

```mermaid
flowchart TD
    A[Interface TypeScript] --> B[Tauri]
    B --> C[Núcleo Rust]
    C --> D[SQLite]
    C --> E[Recursos do Sistema]
    A --> F[Widget Desktop]
    F --> B
```

*Diagrama conceitual da implementação desktop. Não representa necessariamente todos os módulos internos.*

---

## 🌱 Evolução do projeto

O desenvolvimento está organizado em etapas para preservar a identidade do aplicativo original e permitir a evolução gradual da experiência desktop.

| Etapa | Objetivo |
|---|---|
| Base original | Preservar a experiência e funcionalidades do Tomato |
| Fundação desktop | Estruturar a aplicação com Rust, Tauri e TypeScript |
| Interface | Desenvolver a experiência desktop com Material Design 3 |
| Widget | Implementar uma janela independente de produtividade |
| Integração | Sincronizar preferências e persistência local |
| Evolução contínua | Aprimorar estabilidade, testes e funcionalidades |

A implementação desktop possui uma linha de desenvolvimento própria, identificada pela branch `PomodoroTauri`.

---

## 🧪 Qualidade e testes

A qualidade do projeto é tratada como parte do desenvolvimento, incluindo:

- Testes automatizados da interface.
- Validação dos componentes.
- Testes de persistência.
- Verificação da integração entre interface e backend.
- Validação de comportamento das funcionalidades desktop.

Os resultados e a cobertura devem ser consultados nos testes e workflows correspondentes a cada branch.

---

## 🚀 Executar o projeto

Os procedimentos de instalação e execução dependem da implementação escolhida.

- **Aplicação original:** consulte a documentação e os requisitos da estrutura Kotlin Multiplatform.
- **Aplicação desktop:** consulte a branch [`PomodoroTauri`](https://github.com/TyagoAlves/Pomodoro-Tomato/tree/PomodoroTauri) para os requisitos e procedimentos específicos da implementação Rust/Tauri.

---

## 🗺️ Roadmap

- [ ] Consolidar a experiência desktop.
- [ ] Aprimorar a sincronização entre janela principal e widget.
- [ ] Expandir as opções de personalização.
- [ ] Fortalecer a persistência e recuperação de estado.
- [ ] Ampliar a cobertura de testes automatizados.
- [ ] Melhorar a documentação de arquitetura e desenvolvimento.
- [ ] Continuar aprimorando a experiência multiplataforma.

---

## 🙌 Créditos e projeto original

Este projeto é derivado do [Tomato](https://github.com/nsh07/Tomato), desenvolvido por [nsh07](https://github.com/nsh07).

A implementação original é a base da identidade e da proposta do aplicativo. Este fork busca preservar essa essência enquanto explora novas possibilidades de arquitetura, tecnologias e experiência desktop.

Consulte o repositório original para conhecer seu histórico, licença e contribuições.

---

## 📄 Licença

Consulte o arquivo [`LICENSE`](LICENSE) deste repositório para conhecer os termos aplicáveis ao projeto e às suas contribuições.

---

**Desenvolvido por [Tyago Alves](https://github.com/TyagoAlves)**

🍅 Produtividade, engenharia de software e evolução contínua.
