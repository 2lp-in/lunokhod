# Especificação: Forma da prova de vermelho por tipo de projeto (spec-207)

## 1. Contexto e Motivação
Este ticket (lunokhod#38) dá à spec-207 (prova de vermelho executável da fase 4, lumen/cccp#207) uma **forma por tipo de projeto**. Como escrita, a spec-207 só prevê a forma Rust: a guarda extrai nomes de `#[test]`, executa via `cargo test` e recusa qualquer outro projeto com `ERR_RED_PROOF_UNSUPPORTED`. Em projeto **shell** — suítes `tests/*.sh` executadas — a prova real existe (suíte executada com falhas nomeadas na ph4 e verde na ph5), mas numa forma que a guarda não lê; o ciclo só anda com `--force` registrado à mão, ciclo após ciclo (medido na bancada e2e_ap_federation: e2e#93, #95, #101, #104, #106, #108, #110 e anteriores).

Agravante medido (e2e#108): com o trailer `Red-Proof:` presente no commit da ph4, a guarda da ph5 reexecutou os nomes da prova como filtros de `cargo test` e os reprovou pra sempre — a forma canônica de registrar a prova, em projeto shell, *piorava* o comportamento da guarda, e o trailer teve que ser removido por amend.

Este documento define a forma. A implementação da guarda é do cccp (cccp#236); a conferência do registro no histórico é da GOSPLAN-016 (§5).

## 2. Detecção Determinística do Tipo de Projeto
A guarda classifica o projeto antes de qualquer prova, nesta ordem, sem heurística de conteúdo:

1. **Rust** — existe `Cargo.toml` na raiz do repositório. Vale a forma Rust da spec-207, **inalterada**.
2. **Shell** — não existe `Cargo.toml` na raiz **e** há arquivos executáveis sob `tests/` envolvidos no ciclo (no diff da fase 4; no trailer da fase 4, para a fase 5). Vale a forma do §3.
3. **Não suportado / sem prova possível** — nenhum dos dois: o ciclo é recusado com erro nomeado, nunca com silêncio nem aprovação vazia:
   - nenhum teste identificável → `ERR_RED_PROOF_NO_TESTS`;
   - stack detectada sem forma definida → `ERR_RED_PROOF_UNSUPPORTED`, nomeando a stack detectada.

A precedência é parte da forma: `Cargo.toml` na raiz decide por Rust mesmo que existam scripts sob `tests/` (suítes auxiliares de projeto Rust não viram prova shell).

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
   Red-Proof: pre=<sha-da-árvore-anterior> tests=<total-executados> failed=<caminho1,caminho2,...>
   ```

   `tests` é o total de testes executados contra a árvore anterior; `failed` lista, por caminho e separados por vírgula, os que saíram ≠ 0. Lista vazia invalida a prova — prova sem vermelho não é prova.

O worktree temporário é removido em todos os caminhos (sucesso, vermelho recusado, erro), como na forma Rust.

### 3.3 Verde (fase 5, o espelho)
Antes de gravar o commit da fase 5, a guarda localiza o commit ph4 mais recente, lê o trailer (ausente → `ERR_RED_PROOF_MISSING`; `pre` divergente do pai real → `ERR_RED_PROOF_DIVERGENT`, como na forma Rust) e **executa diretamente pelo caminho**, na árvore atual, cada teste listado em `failed=`:

- todos saem **0** → verde conferido, o commit avança;
- algum sai **≠ 0** → recusa com `ERR_RED_PROOF_STILL_RED`, **nomeando os testes que falham**.

Os nomes da prova shell são caminhos executáveis: **nunca** são reexecutados como filtros de `cargo test` nem de outro executor (o episódio do e2e#108 é o comportamento proibido por esta forma).

## 4. Forma Rust Inalterada
Nada muda para projeto Rust: extração de nomes de `#[test]`/`#[tokio::test]`, execução via `cargo test`, erros e trailer como na spec-207 original. A detecção do §2 é o único ponto de contato, e ela preserva o comportamento atual em qualquer repo com `Cargo.toml`.

## 5. O Registro no Histórico (GOSPLAN-016)
A GOSPLAN-016 (`RED-PROOF-RECORD-HISTORY`, `docs/dev/red-proof-record-history.md`) confere o registro sem reexecutar prova, e o formato do trailer é único para as duas formas. O que esta forma acrescenta à conferência do registro é a **coerência dos nomes**:

- entrada de `failed=` **sem** `/` é nome de teste Rust — nenhuma restrição nova;
- entrada de `failed=` que **é um caminho** (contém `/`) só pode ser nome de teste shell, e teste shell mora sob `tests/` (§3.1): caminho fora de `tests/` não corresponde a prova shell possível → o registro é inválido, `ERR_RED_PROOF_RECORD_INVALID`.

Sem essa coerência, o avaliador aceitaria como prova shell um caminho que a guarda jamais executaria como teste — o registro viraria carimbo de formato. A conferência continua estrutural (não lê o conteúdo dos arquivos nem reexecuta suítes), no mesmo desenho da GOSPLAN-016.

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

## 7. Testes do Avaliador
No padrão de `tests/red_proof_record_test.rs` (lunokhod#20): fixtures git temporários com a definição real da GOSPLAN-016 lida do catálogo do repositório, cobrindo a tabela do §6 — forma shell válida (simples, aninhada e mista) e a coerência de caminho (fora de `tests/`, sozinho e misturado). A fase 7 muta o script da regra (remover a coerência de caminho) e o mutante deve morrer na suíte.
