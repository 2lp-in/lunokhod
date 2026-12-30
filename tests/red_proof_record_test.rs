//! Testes da regra GOSPLAN-016 (RED-PROOF-RECORD-HISTORY), lunokhod#20.
//! A linhagem por conteúdo (`fp=`, cccp#276) é coberta pelo lunokhod#47.
//!
//! A regra confere, no histórico git (escopo `git-history`), o registro da
//! prova de vermelho gerado pelo cccp no commit de fase 4 (cccp#207): o
//! trailer `Red-Proof: pre=<sha> tests=<n> failed=<nomes>` precisa existir,
//! estar bem-formado, apontar para o pai real do commit de fase 4 e ter uma
//! fase 5 posterior do mesmo ticket. Sem registro válido, o ciclo é dado
//! como não comprovado.
//!
//! Os fixtures são repositórios git temporários criados com `git`, e o
//! catálogo-fixture é montado a partir da definição real da GOSPLAN-016 no
//! catálogo do repositório — nenhuma cópia de script mora aqui. O suporte do
//! motor (`parents` em `gost.git_commits`) é testado no mesmo arquivo.

use lunokhod::{create_lua_environment, evaluate_lua_rules_for_scope, load_rules_from_repo};
use lunokhod::{AuditCheck, CheckStatus};
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_fixture(tag: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("lunokhod_redproof_{}_{}", tag, nonce));
    std::fs::create_dir_all(dir.join(".gost")).unwrap();
    dir
}

/// Instala no fixture a definição real da GOSPLAN-016, lida do catálogo do
/// repositório.
fn install_rule(dir: &Path) {
    let rules = load_rules_from_repo(Path::new(env!("CARGO_MANIFEST_DIR")));
    let rule = rules
        .get("GOSPLAN-016")
        .expect("catálogo do repositório deve conter a regra GOSPLAN-016");
    let mut content = String::new();
    content.push_str("[rules.GOSPLAN-016]\n");
    if let Some(tier) = rule.tier {
        content.push_str(&format!("tier = {}\n", tier));
    }
    content.push_str(&format!("name = {:?}\n", rule.name));
    content.push_str(&format!("description = {:?}\n", rule.description));
    content.push_str(&format!("severity = {:?}\n", rule.severity));
    content.push_str(&format!("scope = {:?}\n", rule.scope));
    content.push_str(&format!("script = '''\n{}'''\n", rule.script));
    content.push_str("\n[rules.GOSPLAN-016.messages]\n");
    for (k, v) in &rule.messages {
        content.push_str(&format!("{} = {:?}\n", k, v));
    }
    std::fs::write(dir.join(".gost").join("rules.toml"), content).unwrap();
}

fn evaluate_fixture(dir: &Path) -> AuditCheck {
    let checks = evaluate_lua_rules_for_scope(dir, &[], "en", Some("git-history"));
    checks
        .into_iter()
        .find(|c| c.code == "GOSPLAN-016")
        .expect("a avaliação deve produzir o veredito da GOSPLAN-016")
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git deve estar disponível para os fixtures");
    assert!(
        out.status.success(),
        "git {:?} falhou: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git_init(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
}

fn git_commit(dir: &Path, header: &str, body: &str) -> String {
    git(
        dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            header,
            "-m",
            body,
        ],
    );
    git(dir, &["rev-parse", "HEAD"])
}

fn trailer(pre: &str) -> String {
    format!("Red-Proof: pre={} tests=3 failed=test_a,test_b", pre)
}

/// Monta a base comum: fixture + regra instalada + repo git com um commit
/// inicial. Retorna o SHA do commit base (o pai real do commit de fase 4).
fn fixture_with_base(tag: &str) -> (PathBuf, String) {
    let dir = temp_fixture(tag);
    install_rule(&dir);
    git_init(&dir);
    let base = git_commit(&dir, "chore: base do fixture", "commit inicial");
    (dir, base)
}

// ---------- Lado que passa ----------

#[test]
fn test_valid_record_with_full_pre_passes() {
    let (dir, base) = fixture_with_base("validfull");
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &trailer(&base));
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "registro válido deve passar: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_valid_record_with_short_pre_passes() {
    let (dir, base) = fixture_with_base("validshort");
    let short = &base[..7];
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &trailer(short));
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "pre curto (prefixo do pai) deve passar: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_history_without_phases_4_and_5_passes() {
    let (dir, _base) = fixture_with_base("fasttrack");
    git_commit(&dir, "docs: especificar (ref #42 - ph3)", "spec");
    git_commit(&dir, "docs: fechar (closes #42 - ph9)", "laudo");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "fast-track sem fases 4/5 não é julgado: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Lado que dispara ----------

#[test]
fn test_ph4_without_trailer_fails_missing() {
    let (dir, _base) = fixture_with_base("notrailer");
    let ph4 = git_commit(&dir, "test: testes novos (ref #42 - ph4)", "sem registro");
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains(&ph4),
        "o erro deve nomear o commit de fase 4: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph4_with_zero_tests_fails_invalid() {
    let (dir, base) = fixture_with_base("zerotests");
    let body = format!("Red-Proof: pre={} tests=0 failed=test_a", base);
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &body);
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains("malformed") || check.detail.contains("invalid"),
        "o erro deve indicar registro inválido: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph4_without_failed_list_fails_invalid() {
    let (dir, base) = fixture_with_base("nofailed");
    let body = format!("Red-Proof: pre={} tests=3", base);
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &body);
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains("malformed") || check.detail.contains("invalid"),
        "prova sem vermelho não é prova: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph4_with_divergent_pre_fails() {
    let (dir, _base) = fixture_with_base("divergent");
    let ph4 = git_commit(
        &dir,
        "test: testes novos (ref #42 - ph4)",
        &trailer("abcdefabcdefabcdefabcdefabcdefabcdefabcd"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains(&ph4),
        "o erro deve nomear o commit divergente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph4_without_later_ph5_fails() {
    let (dir, base) = fixture_with_base("noph5");
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &trailer(&base));
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains("Phase 5") || check.detail.contains("ph5"),
        "o erro deve indicar a fase 5 ausente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph5_without_ph4_fails_missing() {
    let (dir, _base) = fixture_with_base("noph4");
    let ph5 = git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde direto");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains(&ph5),
        "o erro deve nomear o commit de fase 5 órfão: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph5_of_another_ticket_does_not_count() {
    let (dir, base) = fixture_with_base("otherticket");
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &trailer(&base));
    git_commit(&dir, "feat: outra frente (ref #77 - ph5)", "verde alheio");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "fase 5 de outro ticket não comprova o ciclo"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Mutantes e fronteiras (fase 7) ----------

#[test]
fn test_ph4_with_non_hex_pre_fails_invalid() {
    let (dir, _base) = fixture_with_base("nonhex");
    let body = "Red-Proof: pre=zzzzzzz tests=3 failed=test_a".to_string();
    git_commit(&dir, "test: testes novos (ref #42 - ph4)", &body);
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains("malformed") || check.detail.contains("invalid"),
        "pre não-hex deve ser inválido: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph5_before_ph4_does_not_count() {
    let (dir, base) = fixture_with_base("ph5before");
    // Um ciclo anterior completo e um novo ph4 sem ph5 posterior: a fase 5
    // antiga, mais velha que o ph4, não comprova o ciclo novo.
    git_commit(&dir, "test: ciclo um (ref #42 - ph4)", &trailer(&base));
    let ph5_old = git_commit(&dir, "feat: ciclo um (ref #42 - ph5)", "verde");
    git_commit(&dir, "test: ciclo dois (ref #42 - ph4)", &trailer(&ph5_old));
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "fase 5 anterior ao ph4 não conta como posterior"
    );
    assert!(
        check.detail.contains("Phase 5") || check.detail.contains("ph5"),
        "o erro deve indicar a fase 5 ausente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_complete_cycle_does_not_shield_broken_cycle() {
    let (dir, base) = fixture_with_base("twotickets");
    git_commit(&dir, "test: ciclo bom (ref #42 - ph4)", &trailer(&base));
    git_commit(&dir, "feat: ciclo bom (ref #42 - ph5)", "verde");
    let broken = git_commit(&dir, "test: ciclo quebrado (ref #77 - ph4)", "sem registro");
    git_commit(&dir, "feat: ciclo quebrado (ref #77 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(
        check.detail.contains(&broken),
        "o erro deve nomear o ph4 do ciclo quebrado: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Forma shell (lunokhod#38) ----------
//
// Na forma shell da spec-207 (docs/dev/red-proof-forma-por-projeto.md), os
// nomes em `failed=` são caminhos relativos dos arquivos executáveis sob
// `tests/`. O registro vale com esses caminhos; caminho fora de `tests/`
// não corresponde a prova shell possível e invalida o registro.

fn trailer_failed(pre: &str, failed: &str) -> String {
    format!("Red-Proof: pre={} tests=3 failed={}", pre, failed)
}

#[test]
fn test_shell_form_record_passes() {
    let (dir, base) = fixture_with_base("shellvalid");
    git_commit(
        &dir,
        "test: suites novas (ref #42 - ph4)",
        &trailer_failed(&base, "tests/contrato.sh,tests/smoke.sh"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "registro shell com caminhos sob tests/ deve passar: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_shell_form_nested_path_passes() {
    let (dir, base) = fixture_with_base("shellnested");
    git_commit(
        &dir,
        "test: suite nova (ref #42 - ph4)",
        &trailer_failed(&base, "tests/e2e/contrato.sh"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "caminho shell aninhado sob tests/ deve passar: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_shell_form_mixed_with_rust_names_passes() {
    let (dir, base) = fixture_with_base("shellmixed");
    git_commit(
        &dir,
        "test: provas novas (ref #42 - ph4)",
        &trailer_failed(&base, "tests/contrato.sh,test_a"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "caminho shell válido misturado com nome Rust deve passar: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_shell_path_outside_tests_fails_invalid() {
    let (dir, base) = fixture_with_base("shelloutside");
    git_commit(
        &dir,
        "test: suite nova (ref #42 - ph4)",
        &trailer_failed(&base, "src/contrato.sh"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "caminho fora de tests/ não é prova shell possível"
    );
    assert!(
        check.detail.contains("malformed") || check.detail.contains("invalid"),
        "o erro deve indicar registro inválido: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_shell_path_mixed_with_outside_path_fails_invalid() {
    let (dir, base) = fixture_with_base("shellmixedout");
    git_commit(
        &dir,
        "test: suites novas (ref #42 - ph4)",
        &trailer_failed(&base, "tests/contrato.sh,src/x.sh"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "um caminho fora de tests/ basta para invalidar o registro"
    );
    assert!(
        check.detail.contains("malformed") || check.detail.contains("invalid"),
        "o erro deve indicar registro inválido: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Forma shell: fronteiras (fase 7) ----------

#[test]
fn test_shell_path_with_dot_prefix_fails_invalid() {
    let (dir, base) = fixture_with_base("shelldotprefix");
    git_commit(
        &dir,
        "test: suite nova (ref #42 - ph4)",
        &trailer_failed(&base, "./tests/contrato.sh"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "caminho com prefixo ./ não é o caminho relativo canônico sob tests/"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_shell_path_with_uppercase_tests_fails_invalid() {
    let (dir, base) = fixture_with_base("shelluppercase");
    git_commit(
        &dir,
        "test: suite nova (ref #42 - ph4)",
        &trailer_failed(&base, "TESTS/contrato.sh"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "a forma é sensível a caixa: o diretório de testes é tests/"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Suporte do motor: parents em gost.git_commits ----------

#[test]
fn test_git_commits_exposes_parents() {
    let dir = temp_fixture("parents");
    git_init(&dir);
    let base = git_commit(&dir, "chore: base", "raiz");
    let child = git_commit(&dir, "feat: filho", "segundo");
    let lua = create_lua_environment(&dir).expect("ambiente Lua");
    let (n_parents_child, parent_of_child, n_parents_root): (usize, String, usize) = lua
        .load(
            "local cs = gost.git_commits(10)\n\
             return #cs[1].parents, cs[1].parents[1], #cs[2].parents",
        )
        .eval()
        .unwrap();
    assert_eq!(n_parents_child, 1);
    assert_eq!(parent_of_child, base);
    assert_eq!(n_parents_root, 0);
    assert!(!child.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Linhagem por conteúdo: fp= (lunokhod#47, par do cccp#276) ----------
//
// Desde o cccp#276 o trailer carrega `fp=` — a impressão digital do
// conteúdo da mudança da fase 4. A fase 4 rebaseada (pai novo, mesmo
// conteúdo) confere pela impressão; sem `fp` ou com `fp` divergente, o
// `pre` divergente continua divergência. O motor expõe a impressão de
// cada commit em `diff_fingerprint` (gost.git_commits), com a canonização
// da spec-207 do cccp.

const PRE_NAO_PAI: &str = "abcdefabcdefabcdefabcdefabcdefabcdefabcd";

fn trailer_fp(pre: &str, fp: &str) -> String {
    format!(
        "Red-Proof: pre={} tests=3 failed=test_a,test_b fp={}",
        pre, fp
    )
}

/// Escreve um arquivo e commita só ele: o commit de fase 4 destes fixtures
/// precisa de diff real contra o pai pra ter impressão.
fn git_commit_file(dir: &Path, path: &str, content: &str, header: &str, body: &str) -> String {
    std::fs::write(dir.join(path), content).unwrap();
    git(dir, &["add", path]);
    git(
        dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            header,
            "-m",
            body,
        ],
    );
    git(dir, &["rev-parse", "HEAD"])
}

/// Regrava a mensagem do commit HEAD sem tocar árvore nem pai: a
/// impressão do diff é estável sob amend de mensagem, então o fixture lê
/// a impressão do commit já gravado e cunha o trailer com ela.
fn git_amend_message(dir: &Path, header: &str, body: &str) -> String {
    git(
        dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--amend",
            "-q",
            "-m",
            header,
            "-m",
            body,
        ],
    );
    git(dir, &["rev-parse", "HEAD"])
}

/// Lê a impressão digital que o motor expõe pro commit HEAD.
fn head_fingerprint(dir: &Path) -> String {
    let lua = create_lua_environment(dir).expect("ambiente Lua");
    lua.load("local cs = gost.git_commits(10)\nreturn cs[1].diff_fingerprint")
        .eval()
        .expect("o motor deve expor diff_fingerprint em gost.git_commits")
}

#[test]
fn test_rebased_ph4_with_matching_fp_passes() {
    let (dir, _base) = fixture_with_base("fpmatch");
    git_commit_file(
        &dir,
        "prova.txt",
        "conteudo da prova\n",
        "test: testes novos (ref #42 - ph4)",
        &trailer(PRE_NAO_PAI),
    );
    let fp = head_fingerprint(&dir);
    assert_eq!(fp.len(), 16, "a impressão deve ter 16 hex: {}", fp);
    git_amend_message(
        &dir,
        "test: testes novos (ref #42 - ph4)",
        &trailer_fp(PRE_NAO_PAI, &fp),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Pass,
        "ph4 rebaseada com fp conferindo deve passar: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_rebased_ph4_with_wrong_fp_fails_divergent() {
    let (dir, _base) = fixture_with_base("fpwrong");
    git_commit_file(
        &dir,
        "prova.txt",
        "conteudo da prova\n",
        "test: testes novos (ref #42 - ph4)",
        &trailer(PRE_NAO_PAI),
    );
    let fp = head_fingerprint(&dir);
    let wrong = if fp.starts_with('0') {
        "1111111111111111"
    } else {
        "0000000000000000"
    };
    let ph4 = git_amend_message(
        &dir,
        "test: testes novos (ref #42 - ph4)",
        &trailer_fp(PRE_NAO_PAI, wrong),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "fp divergente não salva o pre divergente"
    );
    assert!(
        check.detail.contains(&ph4),
        "o erro deve nomear o commit divergente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_rebased_ph4_with_malformed_fp_fails_divergent() {
    let (dir, _base) = fixture_with_base("fpmalformed");
    git_commit_file(
        &dir,
        "prova.txt",
        "conteudo da prova\n",
        "test: testes novos (ref #42 - ph4)",
        &trailer(PRE_NAO_PAI),
    );
    // O motor expõe a impressão, mas o trailer carrega um fp que não é
    // 16 hex: não é impressão bem-formada e não confere.
    let fp = head_fingerprint(&dir);
    assert_eq!(fp.len(), 16, "a impressão deve ter 16 hex: {}", fp);
    let ph4 = git_amend_message(
        &dir,
        "test: testes novos (ref #42 - ph4)",
        &trailer_fp(PRE_NAO_PAI, "xyz123"),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "fp malformado não salva o pre divergente"
    );
    assert!(
        check.detail.contains(&ph4),
        "o erro deve nomear o commit divergente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph4_with_ancestor_pre_without_fp_fails_divergent() {
    let (dir, base) = fixture_with_base("fpancestor");
    // O pre aponta pro avô do ph4: commit real do histórico, mas não pai.
    // Sem fp, a linhagem é estrita por pre — ancestral não confere.
    git_commit(&dir, "feat: passo intermediario", "meio");
    let ph4 = git_commit(
        &dir,
        "test: testes novos (ref #42 - ph4)",
        &trailer(&base),
    );
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "pre ancestral sem fp não confere: a conferência é pelo pai"
    );
    assert!(
        check.detail.contains(&ph4),
        "o erro deve nomear o commit divergente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Linhagem por conteúdo: mutantes e fronteiras (fase 7) ----------

#[test]
fn test_rebased_ph4_with_matching_fp_but_no_ph5_fails() {
    let (dir, _base) = fixture_with_base("fpbutnoph5");
    git_commit_file(
        &dir,
        "prova.txt",
        "conteudo da prova\n",
        "test: testes novos (ref #42 - ph4)",
        &trailer(PRE_NAO_PAI),
    );
    let fp = head_fingerprint(&dir);
    git_amend_message(
        &dir,
        "test: testes novos (ref #42 - ph4)",
        &trailer_fp(PRE_NAO_PAI, &fp),
    );
    // Sem fase 5: o fp confere a linhagem, mas não substitui o ciclo.
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "fp conferindo não dispensa a fase 5 posterior"
    );
    assert!(
        check.detail.contains("Phase 5") || check.detail.contains("ph5"),
        "o erro deve indicar a fase 5 ausente: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_ph4_with_matching_fp_but_zero_tests_fails_invalid() {
    let (dir, _base) = fixture_with_base("fpbutinvalid");
    git_commit_file(
        &dir,
        "prova.txt",
        "conteudo da prova\n",
        "test: testes novos (ref #42 - ph4)",
        &trailer(PRE_NAO_PAI),
    );
    let fp = head_fingerprint(&dir);
    let body = format!(
        "Red-Proof: pre={} tests=0 failed=test_a fp={}",
        PRE_NAO_PAI, fp
    );
    git_amend_message(&dir, "test: testes novos (ref #42 - ph4)", &body);
    git_commit(&dir, "feat: implementacao (ref #42 - ph5)", "verde");
    // A validade do registro vem antes da linhagem: fp não salva
    // registro malformado.
    let check = evaluate_fixture(&dir);
    assert_eq!(
        check.status,
        CheckStatus::Fail,
        "fp conferindo não salva registro inválido"
    );
    assert!(
        check.detail.contains("malformed") || check.detail.contains("invalid"),
        "o erro deve indicar registro inválido: {}",
        check.detail
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_git_commits_diff_fingerprint_changes_with_content() {
    let dir = temp_fixture("fpchanges");
    git_init(&dir);
    std::fs::write(dir.join("alvo.txt"), "linha um\n").unwrap();
    let base = git_commit_all(&dir, "chore: base", "raiz");
    std::fs::write(dir.join("alvo.txt"), "linha um\nlinha dois\n").unwrap();
    git_commit_all(&dir, "feat: versao a", "a");
    let fp_a = head_fingerprint(&dir);
    git(&dir, &["checkout", "-q", &base]);
    std::fs::write(dir.join("alvo.txt"), "linha um\noutra linha\n").unwrap();
    git_commit_all(&dir, "feat: versao b", "b");
    let fp_b = head_fingerprint(&dir);
    assert_ne!(
        fp_a, fp_b,
        "conteúdo diferente imprime diferente: a impressão não é constante"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- Suporte do motor: diff_fingerprint em gost.git_commits ----------

/// Commita tudo que estiver na árvore de trabalho do fixture.
fn git_commit_all(dir: &Path, header: &str, body: &str) -> String {
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            header,
            "-m",
            body,
        ],
    );
    git(dir, &["rev-parse", "HEAD"])
}

#[test]
fn test_git_commits_exposes_diff_fingerprint() {
    let dir = temp_fixture("fingerprint");
    git_init(&dir);
    std::fs::write(dir.join("alvo.txt"), "linha um\n").unwrap();
    git_commit_all(&dir, "chore: base", "raiz");
    std::fs::write(dir.join("alvo.txt"), "linha um\nlinha dois\n").unwrap();
    git_commit_all(&dir, "feat: adiciona linha dois", "mudanca");
    let lua = create_lua_environment(&dir).expect("ambiente Lua");
    let (fp_head, fp_root): (String, String) = lua
        .load(
            "local cs = gost.git_commits(10)\n\
             return cs[1].diff_fingerprint, cs[2].diff_fingerprint",
        )
        .eval()
        .unwrap();
    // Valor dourado: SHA-256 de "file:alvo.txt\n+linha dois\n" truncado
    // em 16 hex — a forma canônica da spec-207, calculada por
    // implementação independente sobre a saída do `git diff`.
    assert_eq!(fp_head, "a09b37a523a06c0a");
    assert_eq!(fp_root, "", "commit raiz não tem diff calculável");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_git_commits_diff_fingerprint_delete_and_no_trailing_newline() {
    let dir = temp_fixture("fpdelete");
    git_init(&dir);
    std::fs::write(dir.join("a.txt"), "um\ndois\n").unwrap();
    std::fs::write(dir.join("b.txt"), "para apagar\n").unwrap();
    git_commit_all(&dir, "chore: base", "raiz");
    // Linha nova sem newline final (o marcador "\ No newline" não entra
    // na forma canônica) e um arquivo apagado (linhas removidas entram).
    std::fs::write(dir.join("a.txt"), "um\ndois\ntres").unwrap();
    std::fs::remove_file(dir.join("b.txt")).unwrap();
    git_commit_all(&dir, "feat: muda e apaga", "mudanca");
    // Valor dourado: SHA-256 de
    // "file:a.txt\n+tres\nfile:b.txt\n-para apagar\n" truncado em 16 hex.
    assert_eq!(head_fingerprint(&dir), "fe8e608882b60c04");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_git_commits_diff_fingerprint_ignores_version_metadata() {
    let dir = temp_fixture("fpmetadata");
    git_init(&dir);
    std::fs::write(dir.join("VERSION"), "1.0.0\n").unwrap();
    std::fs::write(dir.join("Cargo.toml"), "version = \"1.0.0\"\n").unwrap();
    std::fs::write(dir.join("Cargo.lock"), "version = 3\n").unwrap();
    git_commit_all(&dir, "chore: base", "raiz");
    std::fs::write(dir.join("VERSION"), "1.0.1\n").unwrap();
    std::fs::write(dir.join("Cargo.toml"), "version = \"1.0.1\"\n").unwrap();
    std::fs::write(dir.join("Cargo.lock"), "version = 4\n").unwrap();
    git_commit_all(&dir, "chore: carimbo de versao", "so metadados");
    // Só metadados de versão mudaram: a forma canônica é vazia e a
    // impressão é a do vazio (SHA-256 de "" truncado em 16 hex).
    assert_eq!(head_fingerprint(&dir), "e3b0c44298fc1c14");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_git_commits_diff_fingerprint_survives_rebase() {
    let dir = temp_fixture("fprebase");
    git_init(&dir);
    std::fs::write(dir.join("doc.txt"), "l1\nl2\nl3\nl4\nl5\n").unwrap();
    let base = git_commit_all(&dir, "chore: base", "raiz");
    std::fs::write(dir.join("doc.txt"), "l1\nl2\nL3\nl4\nl5\n").unwrap();
    let mudanca = git_commit_all(&dir, "feat: muda a linha tres", "mudanca");
    let lua = create_lua_environment(&dir).expect("ambiente Lua");
    let (fp_original, pai_original): (String, String) = lua
        .load(
            "local cs = gost.git_commits(10)\n\
             return cs[1].diff_fingerprint, cs[1].parents[1]",
        )
        .eval()
        .unwrap();
    assert_eq!(pai_original, base);
    // Nova base: uma linha a mais no topo do mesmo arquivo — o contexto
    // do hunk muda, o conteúdo da mudança não.
    git(&dir, &["checkout", "-q", &base]);
    std::fs::write(dir.join("doc.txt"), "l0\nl1\nl2\nl3\nl4\nl5\n").unwrap();
    git_commit_all(&dir, "feat: nova base", "contexto novo");
    git(
        &dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "cherry-pick",
            &mudanca,
        ],
    );
    let (fp_rebaseado, pai_rebaseado): (String, String) = lua
        .load(
            "local cs = gost.git_commits(10)\n\
             return cs[1].diff_fingerprint, cs[1].parents[1]",
        )
        .eval()
        .unwrap();
    assert_ne!(pai_rebaseado, pai_original, "o rebase troca o pai");
    assert_eq!(
        fp_original, fp_rebaseado,
        "a impressão é do conteúdo: sobrevive ao rebase"
    );
    assert!(!fp_original.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_git_commits_diff_fingerprint_of_merge_uses_first_parent() {
    let dir = temp_fixture("fpmerge");
    git_init(&dir);
    std::fs::write(dir.join("comum.txt"), "base\n").unwrap();
    git_commit_all(&dir, "chore: base", "raiz");
    git(&dir, &["checkout", "-q", "-b", "feat/lateral"]);
    std::fs::write(dir.join("lateral.txt"), "lateral\n").unwrap();
    git_commit_all(&dir, "feat: arquivo lateral", "ramo");
    let fp_lateral = head_fingerprint(&dir);
    git(&dir, &["checkout", "-q", "main"]);
    std::fs::write(dir.join("principal.txt"), "principal\n").unwrap();
    git_commit_all(&dir, "feat: arquivo principal", "trunk");
    git(
        &dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge feat/lateral",
            "feat/lateral",
        ],
    );
    // O diff do merge contra o primeiro pai é exatamente a mudança do
    // ramo lateral: a impressão é a do commit lateral.
    assert_eq!(head_fingerprint(&dir), fp_lateral);
    assert!(!fp_lateral.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_git_commits_exposes_merge_parents() {
    let dir = temp_fixture("mergeparents");
    git_init(&dir);
    git_commit(&dir, "chore: base", "raiz");
    git(&dir, &["checkout", "-q", "-b", "feat/lateral"]);
    git_commit(&dir, "feat: lateral", "ramo");
    git(&dir, &["checkout", "-q", "main"]);
    git_commit(&dir, "feat: principal", "trunk");
    git(
        &dir,
        &[
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge feat/lateral",
            "feat/lateral",
        ],
    );
    let lua = create_lua_environment(&dir).expect("ambiente Lua");
    let n_parents_merge: usize = lua
        .load("local cs = gost.git_commits(10)\nreturn #cs[1].parents")
        .eval()
        .unwrap();
    assert_eq!(
        n_parents_merge, 2,
        "commit de merge deve expor os dois pais"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
