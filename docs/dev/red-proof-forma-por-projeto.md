# Especificação: Forma da prova de vermelho por tipo de projeto (spec-207)

## 1. Contexto e Motivação
Este ticket (lunokhod#38) dá à spec-207 (prova de vermelho executável da fase 4, lumen/cccp#207) uma **forma por tipo de projeto**. Como escrita, a spec-207 só prevê a forma Rust: a guarda extrai nomes de `#[test]`, executa via `cargo test` e recusa qualquer outro projeto com `ERR_RED_PROOF_UNSUPPORTED`. Em projeto **shell** — suítes `tests/*.sh` executadas — a prova real existe (suíte executada com falhas nomeadas na ph4 e verde na ph5), mas numa forma que a guarda não lê; o ciclo só anda com `--force` registrado à mão, ciclo após ciclo (medido na bancada e2e_ap_federation: e2e#93, #95, #101, #104, #106, #108, #110 e anteriores).

Agravante medido (e2e#108): com o trailer `Red-Proof:` presente no commit da ph4, a guarda da ph5 reexecutou os nomes da prova como filtros de `cargo test` e os reprovou pra sempre — a forma canônica de registrar a prova, em projeto shell, *piorava* o comportamento da guarda, e o trailer teve que ser removido por amend.

Este documento define a forma. A implementação da guarda é do cccp (cccp#236); a conferência do registro no histórico é da GOSPLAN-016 (§5).

### 1.1 A precedência pela raiz deixou o repo híbrido de fora (lunokhod#43)
A primeira versão desta forma (lunokhod#38) decidia a stack **pela raiz do repo**: `Cargo.toml` na raiz ⇒ forma Rust. Medido em 2026-12-27 na bancada e2e_ap_federation (e2e#118, já com a guarda nova do cccp#236): a bancada é **híbrida** — `Cargo.toml` na raiz (workspace virtual do crate do agente) **e** suítes de protocolo shell sob `tests/` — então caiu na forma Rust e a ph4 barrou com `ERR_RED_PROOF_NO_TESTS` mesmo com teste shell staged e provado falhando à mão. O repo que motivou a forma shell ficou fora dela pela precedência. A bancada precisou de `--force` nomeado em cinco ciclos por este desenho (e2e#112, #113, #116, #118, #120).

Este ticket (lunokhod#43, par do cccp#251) corrige a precedência: a forma se decide **pelo conteúdo do ciclo** — os testes novos/alterados que o stage da fase 4 carrega —, não pela raiz do repo. A detecção continua determinística, sem heurística: cada família de testes é identificada pela sua marca estrutural própria (§2), e a raiz só é consultada para nomear a recusa de um ciclo sem nenhum teste identificável.

## 2. A Decisão da Forma pelo Conteúdo do Ciclo
Antes de qualquer prova, a guarda extrai do stage da fase 4 os testes novos/alterados **por família**, sem olhar a raiz:

- **Família Rust** — nomes extraídos de `#[test]`/`#[tokio::test]` seguidos de `fn <nome>` e de cabeçalhos de hunk com `fn`, como na spec-207 original.
- **Família shell** — arquivos **executáveis** sob `tests/` adicionados ou modificados no stage, nomeados pelo caminho relativo à raiz (§3.1).

A decisão é a tabela — determinística, nesta ordem:

| Caso | Conteúdo do stage da ph4 | Forma |
|---|---|---|
| Rust puro | só família Rust | Rust (§4) |
| Shell puro | só família shell | shell (§3) |
| Híbrido, ciclo shell | `Cargo.toml` na raiz + só família shell | shell (§3) |
| Híbrido, ciclo Rust | `Cargo.toml` na raiz + só família Rust | Rust (§4) |
| Misto | as duas famílias | mista (§2.1) |
| Sem prova possível | nenhuma família | recusa nomeada (§2.2) |

`Cargo.toml` na raiz **não** desvia um ciclo shell para a forma Rust, nem um ciclo Rust para a forma shell: quem decide é o que o ciclo carrega. Suíte shell auxiliar staged num ciclo Rust não vira prova por acidente — ela só entra na prova se for ela o teste novo/alterado do stage (família shell presente ⇒ forma shell ou mista, pelas linhas da tabela).

### 2.1 A forma mista
Com as duas famílias no stage, **cada família é provada no seu caminho**: a família Rust executa via `cargo test` contra a árvore anterior; a família shell executa diretamente pelo caminho, na mesma árvore anterior. O registro é **único**, no formato de sempre:

```
Red-Proof: pre=<sha-da-árvore-anterior> tests=<total-das-duas-famílias> failed=<vermelhos-das-duas-famílias> fp=<impressão-do-conteúdo>
```

O `fp=` é a impressão digital do conteúdo da mudança (cccp#276, §5): cunhado pela guarda junto da prova; registros anteriores a ele não o carregam e só conferem por `pre`.

Cada família presente precisa de **ao menos um vermelho** na sua prova: família inteira verde ao lado de outra vermelha é recusada com `ERR_RED_PROOF_BORN_GREEN`, nomeando a família que nasceu verde — teste que nasce verde não prova nada, em nenhuma família, e a vermelhidão da outra não o cobre. As duas famílias inteiras verdes são o nascido-verde comum das formas puras (e a classe de isenção do gost#112 se aplica como nelas, pelo registro substituto).

### 2.2 Sem teste identificável: fail-fast nomeado
Nenhuma família identificada no stage → o ciclo é recusado com erro nomeado, nunca com silêncio nem aprovação vazia:

- regra geral → `ERR_RED_PROOF_NO_TESTS`;
- exceção nomeada: repo **sem** `Cargo.toml` na raiz, **sem** nenhum executável sob `tests/` e **com** marcador de stack sem forma definida (`package.json` → node, `go.mod` → go, `pyproject.toml` → python, `composer.json` → php) → `ERR_RED_PROOF_UNSUPPORTED`, nomeando a stack detectada (sem marcador, "desconhecida"). É a recusa que os projetos de stack sem forma já recebiam; ela se preserva porque ali o `NO_TESTS` esconderia o motivo real: a stack não tem forma, não falta teste.

## 3. A Forma Shell
### 3.1 O que é um teste
Cada **arquivo executável sob `tests/`** é um teste, nomeado pelo seu **caminho relativo à raiz do repositório** — `tests/contrato.sh`, e subdiretórios valem (`tests/e2e/contrato.sh`). Arquivo sob `tests/` sem bit executável não é teste. Não há extração de nomes de dentro do arquivo: a unidade de prova é o arquivo.

### 3.2 Vermelho (fase 4)
Antes de gravar o commit da fase 4, a guarda:

1. Lê o stage (`git diff --cached`) e identifica os testes **novos ou alterados**: arquivos executáveis sob `tests/` adicionados ou modificados. Nenhum → `ERR_RED_PROOF_NO_TESTS` (fail-fast preservado).
2. Cria um worktree temporário na árvore anterior (HEAD, o pai do commit ph4), copia para ele a versão staged dos arquivos de teste e executa cada teste ali, diretamente pelo caminho.
3. **Vermelho = código de saída ≠ 0.** Exige pelo menos um vermelho entre os testes novos/alterados; se todos saírem 0, o teste nasceu verde e o commit é barrado com `ERR_RED_PROOF_BORN_GREEN`, como na forma Rust.
4. Registra a prova no corpo do commit da fase 4, no **mesmo formato** da forma Rust:

   ```
   Red-Proof: pre=<sha-da-árvore-anterior> tests=<total-executados> failed=<caminho1,caminho2,...> fp=<impressão-do-conteúdo>
   ```

   `tests` é o total de testes executados contra a árvore anterior; `failed` lista, por caminho e separados por vírgula, os que saíram ≠ 0. Lista vazia invalida a prova — prova sem vermelho não é prova.

O worktree temporário é removido em todos os caminhos (sucesso, vermelho recusado, erro), como na forma Rust.

### 3.3 Verde (fase 5, o espelho)
Antes de gravar o commit da fase 5, a guarda localiza o commit ph4 mais recente, lê o trailer (ausente → `ERR_RED_PROOF_MISSING`; `pre` divergente do pai real → `ERR_RED_PROOF_DIVERGENT`, como na forma Rust) e reexecuta, na árvore atual, cada teste listado em `failed=` **no caminho da sua família** (§2): caminho sob `tests/` executa **diretamente pelo caminho**; nome sem `/` executa via `cargo test`. O espelho é por nome, não pelo repo: a presença de `Cargo.toml` na raiz **não** desvia um caminho shell para o cargo (o caso híbrido), e a ausência dele não desvia um nome Rust para a execução direta — nome de família Rust em repo sem `Cargo.toml` é recusado com `ERR_RED_PROOF_UNSUPPORTED` nomeando a stack detectada, como na decisão sem prova do §2.2.

- todos saem **0** (na semântica de verde de cada família) → verde conferido, o commit avança;
- algum não passa → recusa com `ERR_RED_PROOF_STILL_RED`, **nomeando os testes que falham**.

Os nomes da prova shell são caminhos executáveis: **nunca** são reexecutados como filtros de `cargo test` nem de outro executor (o episódio do e2e#108 é o comportamento proibido por esta forma).

## 4. Forma Rust Pura Inalterada
Nada muda para o ciclo Rust puro: extração de nomes de `#[test]`/`#[tokio::test]`, execução via `cargo test`, erros e trailer como na spec-207 original. A decisão do §2 é o único ponto de contato — ela muda **quando** cada forma se aplica (pelo conteúdo do ciclo, não pela raiz), nunca **como** cada forma prova. Na forma mista, a família Rust é provada exatamente por esta forma, e a família shell exatamente pela do §3.

## 5. O Registro no Histórico (GOSPLAN-016)
A GOSPLAN-016 (`RED-PROOF-RECORD-HISTORY`, `docs/dev/red-proof-record-history.md`) confere o registro sem reexecutar prova, e o formato do trailer é único para as duas formas. O que esta forma acrescenta à conferência do registro é a **coerência dos nomes**:

- entrada de `failed=` **sem** `/` é nome de teste Rust — nenhuma restrição nova;
- entrada de `failed=` que **é um caminho** (contém `/`) só pode ser nome de teste shell, e teste shell mora sob `tests/` (§3.1): caminho fora de `tests/` não corresponde a prova shell possível → o registro é inválido, `ERR_RED_PROOF_RECORD_INVALID`.

Sem essa coerência, o avaliador aceitaria como prova shell um caminho que a guarda jamais executaria como teste — o registro viraria carimbo de formato. A conferência continua estrutural (não lê o conteúdo dos arquivos nem reexecuta suítes), no mesmo desenho da GOSPLAN-016.

A conferência da **linhagem** acompanha o cccp#276 (lunokhod#47): `pre` divergente do pai real **não** é divergência quando o trailer carrega `fp=` bem-formado (16 hex) igual à impressão digital do diff atual do commit de fase 4 — é o caso da fase 4 **rebaseada** (pai novo, mesmo conteúdo), cuja linhagem se confere pelo conteúdo. `fp` diferente — ou ausente, nos registros anteriores ao cccp#276 — com `pre` divergente continua `ERR_RED_PROOF_RECORD_DIVERGENT`: conteúdo de teste alterado depois da prova e trailer transplantado de outro ciclo seguem barrados, porque o diff atual não cunha a mesma impressão. A impressão é calculada pelo motor (`diff_fingerprint` em `gost.git_commits`) com a canonização da spec-207 — forma canônica do diff, SHA-256 truncado em 16 hex, metadados de versão fora — detalhada em `docs/dev/red-proof-record-history.md` (§2 e §4.1). O formato do trailer continua único para as duas formas: o `fp` é do conteúdo da mudança, não da família da prova.

A precedência pelo conteúdo do ciclo (lunokhod#43) **não cria forma de registro nova**: o trailer continua único, e a forma de cada entrada se lê dos próprios nomes — caminho sob `tests/` ⇒ família shell; nome sem `/` ⇒ família Rust. Os registros dos ciclos híbridos e mistos que a guarda passa a produzir (trailer só-shell vindo de repo com `Cargo.toml`, trailer misto) têm exatamente as formas que esta conferência já julga: a tabela do §6 não muda, e nenhum caso novo de registro nasce da nova precedência — quem muda é a guarda, que passa a *produzir* registros que o histórico já sabia conferir.

*Alternativa descartada:* o avaliador conferir a existência atual dos arquivos nomeados. Descartada porque o escopo é `git-history`: o arquivo pode ter sido removido ou renomeado depois, legitimamente; quem confere existência e execução é a guarda, no portão da fase 5.

*Alternativa descartada:* campo novo no trailer para declarar a stack (ex.: `stack=shell`). Descartada porque o formato do registro é único e já verificável: a forma se lê dos próprios nomes (caminho ⇒ shell), e um campo declaratório seria uma segunda fonte de verdade, divergível dos nomes.

## 6. Comportamento Esperado
| Caso (fixture de histórico) | Resultado |
|---|---|
| ph4 com trailer shell válido (`failed=tests/contrato.sh`) + ph5 posterior | passa |
| ph4 com trailer shell aninhado (`failed=tests/e2e/contrato.sh`) + ph5 posterior | passa |
| ph4 com trailer misto válido (`failed=tests/contrato.sh,test_a`) + ph5 posterior | passa |
| ph4 com caminho fora de `tests/` (`failed=src/contrato.sh`) | falha `ERR_RED_PROOF_RECORD_INVALID` |
| ph4 com caminho válido e outro fora (`failed=tests/contrato.sh,src/x.sh`) | falha `ERR_RED_PROOF_RECORD_INVALID` |
| ph4 com trailer Rust (nomes sem `/`), demais casos da GOSPLAN-016 | comportamento inalterado |
| ph4 de ciclo híbrido/misto (só-shell ou misto, repo com `Cargo.toml`) | mesmas linhas acima — o registro não carrega a forma do repo, só os nomes |

## 7. Testes do Avaliador
No padrão de `tests/red_proof_record_test.rs` (lunokhod#20): fixtures git temporários com a definição real da GOSPLAN-016 lida do catálogo do repositório, cobrindo a tabela do §6 — forma shell válida (simples, aninhada e mista) e a coerência de caminho (fora de `tests/`, sozinho e misturado). A fase 7 muta o script da regra (remover a coerência de caminho) e o mutante deve morrer na suíte.

A precedência pelo conteúdo do ciclo (lunokhod#43) não acrescenta caso à suíte do avaliador: ela decide **na guarda** (cccp#251), e o §5 registra por que nenhum caso novo de registro nasce dela. A suíte do #38 já cobre todas as formas de trailer que a nova precedência produz.
