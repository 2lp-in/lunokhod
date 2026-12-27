# CI e espelho no GitHub

Contrato permanente de como a CI do lunokhod se divide entre as duas forjas.

## Canônica

A forja canônica é a Gambi (`gambi.2lp.in/lumen/lunokhod`): tickets, PRs,
ciclo cccp e releases nascem e fecham lá. O GitHub
(`github.com/lumenpink/lunokhod`) é espelho público (vitrine) e runner
externo de checks, alimentado por push mirror da Gambi.

A virada de canônica pro GitHub é decisão separada, fora deste contrato:
enquanto ela não for tomada, issues e PRs vivem na Gambi.

## Workflows

- `.forgejo/workflows/ci.yml` — workflow canônico da Gambi. Roda o job de
  checks (`fmt`, `clippy`, `test`) e, em tag `v*`, os jobs de publicação
  (`publish-crate` pro registro Cargo da Gambi e `publish-banca`). Não mover
  nem separar: os testes de conformidade
  (`tests/ci_workflow_test.rs`, `tests/publish_conformance_test.rs`)
  exigem este arquivo, neste caminho, com os dois conjuntos de jobs.
- `.github/workflows/ci.yml` — workflow do GitHub Actions. Contém o job de
  checks, equivalente ao da Gambi, e — desde o ticket #40 — os jobs de
  **publicação do binário nas releases do GitHub** (ver a seção seguinte).
  Todos os jobs têm a guarda
  `if: github.server_url == 'https://github.com'`: se a Forgejo ler este
  arquivo pelo fallback, os jobs são pulados sem custo.

## Publicação do binário no GitHub (ticket #40)

A casa dos artefatos de build é o GitHub (decisão da Lumen, 2026-12-27: as
imagens e os artefatos da Gambi serão descomissionados). O workflow do
GitHub publica o binário do lunokhod espelhando o molde do cccp
(build → publish → notify):

- **Disparo:** push na `main` ou em tag `v*` (e `workflow_dispatch`). Pull
  request roda só os checks. Os jobs de publicação exigem os checks verdes
  (`needs`) — publica-se somente o SHA aprovado pela esteira.
- **Build:** binário `lunokhod` pra `x86_64-unknown-linux-musl`, estático
  (sem interpretador dinâmico), publicado como o asset avulso
  `lunokhod-linux-amd64` — o nome que os consumidores (imagens gost-ci)
  já conhecem do antigo `nightly` da Gambi.
- **Release:** rolante `latest` (prerelease) pros pushes na `main`; release
  `v<versão>` pras tags. Upload com `--clobber`. Versão dos artefatos:
  `<VERSION>+<YYYYMMDD>.<sha-curto>` no canal rolante; a da tag no estável.
- **Descritores:** um JSON por artefato, no padrão
  `{type, name, version, location, digest}` com `digest` em
  `sha256:<hex>`, publicado como artefato do run pro job final.
- **Notify:** job final, uma vez por (repo, SHA): monta o manifesto
  `ci-manifest.json` a partir dos descritores, publica o manifesto na
  release `latest` e avisa o Gossnab (`ci_ready`) com o token OIDC efêmero
  do run. Endpoint e audiência vêm de variáveis do repo
  (`GOSSNAB_URL`, `GOSSNAB_AUDIENCE`); sem elas, o job é pulado como verde.
- **Credencial:** somente o `GITHUB_TOKEN` do próprio run. Nenhuma
  credencial da Gambi, nenhuma escrita no registro da Gambi a partir do
  GitHub — a publicação do crate no registro Cargo da Gambi continua
  exclusiva do workflow canônico, em tag.
- **Escopo do asset:** só o binário `lunokhod`. O segundo binário do
  pacote, `lk`, é compilado pelos checks mas **não** é asset de release
  por ora — a questão está registrada no ticket #40 e o aceite dele nomeia
  somente o `lunokhod-linux-amd64`.

## Regra de sincronia

Quem muda o job de checks muda os dois arquivos no mesmo ciclo, mantendo
comandos e ordem idênticos. O teste `tests/github_workflow_test.rs` trava a
equivalência dos checks e o contrato de publicação do workflow do GitHub:
publicação só nas releases do GitHub, só com o `GITHUB_TOKEN`, sem
credencial nem registro da Gambi.
