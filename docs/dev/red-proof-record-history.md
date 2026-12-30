# Especificação: Registro da prova de vermelho no histórico (GOSPLAN-016)

## 1. Contexto e Motivação
Este ticket (lunokhod#20) entrega o validador de escopo `git-history`/CI que confere o **registro** da prova de vermelho de um ticket. Depende de lumen/cccp#207 (fechado), que fez a fase 4 do cccp executar a prova e registrá-la num marcador verificável: o trailer `Red-Proof:` no corpo do commit de fase 4, validado estruturalmente na fase 5 e por `verify_red_proof_from_history` no próprio cccp.

O que falta é a conferência do lado do avaliador, sobre o histórico já mergeado — o mesmo desenho da dupla GOSPLAN-003 (`commit-msg`) × GOSPLAN-012 (`git-history`) para o laudo da ph9:

- A GOSPLAN-012 do catálogo estratégico (gosplan#15) confere, na branch, a **existência** de um commit de fase 4 anterior ao de fase 5 do mesmo ticket. Ela não lê o trailer.
- A regra deste ticket confere o **registro**: trailer presente, bem-formado, apontando para o pai real do commit de fase 4, e fase 5 posterior do mesmo ticket. Sem registro válido, o ciclo é dado como não comprovado.

O lunokhod#47 (par do cccp#276) acompanha a evolução do contrato: o cccp passou a cunhar no trailer a **impressão digital do conteúdo** da mudança da fase 4 (`fp=`), e a conferência da linhagem aceita `pre` divergente do pai real quando o `fp` confere com o diff atual do commit — é o que legitima a fase 4 **rebaseada** (pai novo, mesmo conteúdo; caso real mandu#129). Sem o acompanhamento, o ciclo passaria no portão da fase 5 do cccp e cairia nesta regra: o registro é um só, e os dois conferentes precisam falar do mesmo contrato.

## 2. Formato do Registro (contrato do cccp#207)
Linha de trailer no corpo do commit de fase 4:

```
Red-Proof: pre=<sha> tests=<n> failed=<nome1,nome2,...> fp=<16 hex>
```

- `pre`: SHA (hex, 7–40 caracteres) da árvore anterior à mudança — deve ser prefixo de um dos pais reais do commit de fase 4 (ou o pai deve ser prefixo dele, na semântica de `locate_red_proof` do cccp).
- `tests`: inteiro ≥ 1, total de testes novos/alterados executados contra a árvore anterior.
- `failed`: lista não vazia, separada por vírgulas, dos testes que falharam na árvore anterior (os vermelhos). Lista vazia ou ausente invalida o registro — prova sem vermelho não é prova.
- `fp`: **opcional** (cunhado a partir do cccp#276; registros anteriores não o carregam) — impressão digital do conteúdo da mudança da fase 4: SHA-256, truncado nos primeiros 16 hexadecimais, da forma canônica do diff (por arquivo, na ordem do diff: marcador de caminho + linhas removidas e adicionadas, com o sinal; fora linhas de contexto, cabeçalhos de hunk, números de linha e os arquivos de metadado de versão — `VERSION`, `Cargo.toml` e `Cargo.lock`, por nome, em qualquer diretório). É a linhagem por conteúdo: sobrevive ao rebase que reescreve o commit de fase 4, e muda com qualquer alteração do conteúdo provado. Registro sem `fp` só confere por `pre` — sem compatibilidade silenciosa (fail-fast anti-legado, GOST §2.3).

Os nomes em `failed` seguem a forma da prova por tipo de projeto (`docs/dev/red-proof-forma-por-projeto.md`, lunokhod#38; precedência pelo conteúdo do ciclo em lunokhod#43): nomes de teste Rust na família Rust; **caminhos relativos sob `tests/`** na família shell; as duas famílias podem se unir num único trailer na forma mista. Entrada que é caminho (contém `/`) fora de `tests/` não corresponde a prova shell possível e invalida o registro (`ERR_RED_PROOF_RECORD_INVALID`).

## 3. A Regra Nova: GOSPLAN-016 (`RED-PROOF-RECORD-HISTORY`)
- **Tier 2, escopo `git-history`, severidade `error`.** Numeração seguinte livre do catálogo GOSPLAN neste repositório (013–015 são a higiene de tickets, lunokhod#25).
- Percorre `gost.git_commits(200)` (mais novo primeiro) e julga **cada** commit de fase 4 e de fase 5, por ticket:
  1. Para cada commit cujo cabeçalho casa `%- ph4%)` com ticket `#N`:
     - sem linha `Red-Proof:` no corpo → `ERR_RED_PROOF_RECORD_MISSING` {hash, ticket};
     - trailer malformado (`pre` ausente/não-hex/curto, `tests` ausente ou < 1, `failed` ausente ou vazio) → `ERR_RED_PROOF_RECORD_INVALID` {hash, ticket};
     - `pre` não casa com nenhum pai real do commit **e** o trailer não carrega `fp` bem-formado (16 hex) igual à impressão digital do diff atual do commit (`diff_fingerprint`, §4.1) → `ERR_RED_PROOF_RECORD_DIVERGENT` {hash, ticket, pre}; com `fp` conferindo, a linhagem se valida pelo conteúdo — a fase 4 rebaseada é legítima;
     - nenhum commit de fase 5 do mesmo ticket **posterior** ao de fase 4 (mais novo no histórico) → `ERR_RED_PROOF_RECORD_NO_PH5` {hash, ticket}.
  2. Para cada commit de fase 5 de ticket `#N` sem **nenhum** commit de fase 4 do mesmo ticket na janela varrida → `ERR_RED_PROOF_RECORD_MISSING` {hash, ticket} (o ciclo afirma a fase 5 sem o registro da fase 4).
- Retorna `false` na primeira violação, nomeando o commit infrator — mesmo comportamento da GOSPLAN-012.
- Histórico sem commits de fase 4/5 (ciclos de fast-track `docs`/`chore`, que pulam as fases 4–7 por desenho) **passa**: a regra só julga ciclos que afirmam as fases da prova.
- *Alternativa descartada:* Estender a GOSPLAN-012 do catálogo estratégico. Descartada porque ela é escopada na branch corrente e mora noutro catálogo; a janela e a responsabilidade aqui são o histórico mergeado, como na dupla 003/012.
- *Alternativa descartada:* Reexecutar os testes antigos na CI. Descartada no próprio cccp#207: a prova viva acontece no portão da fase 5; no histórico, a conferência é estrutural (trailer × pai × fase 5 posterior), sem custo de worktrees históricos.

## 4. Suporte no Motor: pais em `gost.git_commits`
A conferência `pre` × pai real exige os pais de cada commit, e o primitivo `gost.git_commits` hoje expõe só `hash`, `header`, `body` e `author`. Este ticket estende o motor:

- Cada tabela de commit ganha o campo `parents`: array de strings com os SHAs completos dos pais (vazio em commit raiz, 2+ em merge).
- Mudança aditiva e compatível: regras existentes não leem o campo e não são afetadas. Precedente: a semântica dupla de `gost.count_lines` (lunokhod#19), corrigida no motor em vez de contornada nos scripts.

*Alternativa descartada:* Conferir só a forma do trailer, sem o pai. Descartada porque um trailer bem-formado pode apontar para qualquer SHA — sem o pai, o registro não é verificável e a regra viraria carimbo de formato, não prova.

## 4.1 Impressão digital do diff em `gost.git_commits` (lunokhod#47)
A conferência por conteúdo exige a impressão do diff de cada commit, e o primitivo não expunha diff nenhum. Este ticket estende o motor outra vez, no mesmo desenho aditivo:

- Cada tabela de commit ganha o campo `diff_fingerprint`: a impressão digital do diff do commit contra o **primeiro pai**, calculada com a **mesma canonização** com que o cccp cunha e confere o `fp=` (spec-207 do cccp, "Linhagem da prova após reescrita do histórico"): por arquivo, na ordem do diff, marcador de caminho + linhas removidas/adicionadas com o sinal; fora contexto, cabeçalhos de hunk, números de linha e metadados de versão; SHA-256 truncado nos primeiros 16 hexadecimais.
- Commit raiz (sem pai) carrega impressão **vazia** — sem diff calculável, só confere por `pre`. Merge confere pelo diff contra o primeiro pai, como no montador de histórico do cccp (que toma o primeiro SHA de `%P`).
- Mudança aditiva e compatível: regras que não leem o campo não são afetadas — mesmo precedente do `parents` (§4).

## 5. Comportamento Esperado
| Caso (fixture git) | Resultado |
|---|---|
| ph4 com trailer válido (`pre` = pai real) + ph5 posterior do mesmo ticket | passa |
| ph4 sem trailer | falha `ERR_RED_PROOF_RECORD_MISSING` nomeando o hash |
| ph4 com trailer malformado (`tests=0`, `failed=` vazio, `pre` não-hex) | falha `ERR_RED_PROOF_RECORD_INVALID` |
| ph4 com `pre` divergente do pai real | falha `ERR_RED_PROOF_RECORD_DIVERGENT` |
| ph4 rebaseada (`pre` aponta pra não-pai) com `fp` igual à impressão do diff atual + ph5 posterior | passa |
| ph4 rebaseada com `fp` diferente da impressão do diff atual | falha `ERR_RED_PROOF_RECORD_DIVERGENT` nomeando o hash |
| ph4 rebaseada sem `fp` (registro anterior ao cccp#276) | falha `ERR_RED_PROOF_RECORD_DIVERGENT` |
| ph4 com trailer válido, sem ph5 posterior | falha `ERR_RED_PROOF_RECORD_NO_PH5` |
| ph5 sem nenhum ph4 do ticket na janela | falha `ERR_RED_PROOF_RECORD_MISSING` |
| Histórico sem fases 4/5 (fast-track) ou vazio de ciclos | passa |
| `gost.git_commits` em repo com merge | cada commit expõe `parents` com os SHAs dos pais |

## 6. Testes do Avaliador
Fixtures em diretórios temporários, no padrão do lote de validadores (lunokhod#19/#25): catálogo-fixture montado a partir da definição real da GOSPLAN-016 no catálogo do repositório (sem cópia de script no teste) e repositórios git temporários criados com `git init`/`git commit`, com os cabeçalhos, corpos e trailers sob teste — incluindo o SHA real do commit pai, lido do próprio fixture. A fase 7 muta o script da regra (remover a conferência do pai, aceitar `tests=0`, ignorar a fase 5) e cada mutante deve morrer na suíte.

Os casos de rebase do #47 entram na mesma suíte: o fixture grava o commit de fase 4 com conteúdo real, lê a impressão que o motor expõe (`diff_fingerprint`) e regrava a mensagem com o `fp=` no trailer (amend não muda árvore nem pai — a impressão é estável), com `pre` apontando pra um não-pai. O suporte do motor é testado com valor dourado: a impressão de um diff conhecido, calculada por implementação independente da canonização sobre a saída do `git diff`, precisa ser a que o motor expõe — inclusive vazia em commit raiz e estável entre o commit original e o rebaseado. A fase 7 muta também o ramo novo (remover a conferência por `fp` da regra; remover a exclusão dos metadados de versão da canonização) e cada mutante deve morrer na suíte.
