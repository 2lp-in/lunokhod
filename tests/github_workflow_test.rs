use std::fs;
use std::path::Path;

fn workflow_content() -> String {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let github_yml = manifest_dir.join(".github/workflows/ci.yml");
    assert!(
        github_yml.is_file(),
        ".github/workflows/ci.yml deve existir (workflow do GitHub Actions)"
    );
    fs::read_to_string(&github_yml).expect("ler .github/workflows/ci.yml")
}

#[test]
fn test_github_workflow_mirrors_canonical_checks() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let content = workflow_content();

    assert!(
        content.contains("runs-on: ubuntu-latest"),
        "workflow do GitHub deve usar 'runs-on: ubuntu-latest'"
    );
    assert!(
        content.contains("github.server_url == 'https://github.com'"),
        "jobs devem ter guarda de server_url pra ser no-op se a Forgejo ler o arquivo"
    );

    // Equivalencia com o job de checks do workflow canonico da Gambi.
    let canonical = fs::read_to_string(manifest_dir.join(".forgejo/workflows/ci.yml"))
        .expect("ler .forgejo/workflows/ci.yml");
    for cmd in ["cargo fmt --check", "cargo clippy", "cargo test"] {
        assert!(
            canonical.contains(cmd),
            "workflow canonico deve conter '{cmd}'"
        );
        assert!(
            content.contains(cmd),
            "workflow do GitHub deve espelhar o comando '{cmd}' do canonico"
        );
    }
}

#[test]
fn test_github_workflow_publishes_binary_to_github_releases() {
    let content = workflow_content();

    // Jobs da cadeia de publicacao (molde do cccp: build -> publish -> notify).
    for job in ["build:", "publish:", "notify:"] {
        assert!(
            content.contains(job),
            "workflow do GitHub deve ter o job '{job}' da cadeia de publicacao"
        );
    }

    // Publicacao so a partir de main/tag, nunca de pull request.
    assert!(
        content.contains("refs/heads/main"),
        "publicacao deve ser disparada por push na main"
    );
    assert!(
        content.contains("refs/tags/v"),
        "publicacao deve ser disparada por tag v*"
    );

    // Asset avulso com o nome que os consumidores conhecem, release
    // rolante 'latest' (prerelease) e upload com --clobber.
    assert!(
        content.contains("lunokhod-linux-amd64"),
        "o asset publicado deve se chamar 'lunokhod-linux-amd64'"
    );
    assert!(
        content.contains("gh release create latest"),
        "a release rolante 'latest' deve ser criada quando ausente"
    );
    assert!(
        content.contains("--prerelease"),
        "a release rolante 'latest' deve ser prerelease"
    );
    assert!(
        content.contains("gh release upload"),
        "a publicacao deve usar 'gh release upload'"
    );
    assert!(
        content.contains("--clobber"),
        "o upload deve usar --clobber (release rolante)"
    );

    // Descritores no padrao {type, name, version, location, digest sha256}
    // e manifesto ci_ready pro Gossnab.
    for marker in ["digest", "sha256:", "ci-manifest.json", "ci_ready"] {
        assert!(
            content.contains(marker),
            "workflow deve conter o marcador de descritor/manifesto '{marker}'"
        );
    }
    assert!(
        content.contains("vars.GOSSNAB_URL"),
        "o notify deve ler o endpoint do Gossnab de variavel do repo (pula verde sem ela)"
    );
}

#[test]
fn test_github_workflow_uses_only_github_token() {
    let content = workflow_content();

    // A unica credencial permitida e o GITHUB_TOKEN do proprio run.
    for (idx, _) in content.match_indices("secrets.").collect::<Vec<_>>() {
        assert!(
            content[idx + "secrets.".len()..].starts_with("GITHUB_TOKEN"),
            "workflow do GitHub so pode referenciar secrets.GITHUB_TOKEN"
        );
    }

    // Sem credencial da Gambi, sem escrita no registro da Gambi, sem
    // publicacao de crate a partir do GitHub.
    for forbidden in [
        "cargo publish",
        "gambi.2lp.in/api/packages",
        "crates.2lp.in",
        "REGISTRY_TOKEN",
        "GAMBI_TOKEN",
        "GAMBI_2LP_IN_TOKEN",
        "FORGEJO_TOKEN",
        "GIT_2LP_TOKEN",
    ] {
        assert!(
            !content.contains(forbidden),
            "workflow do GitHub nao deve conter '{forbidden}'"
        );
    }
}
