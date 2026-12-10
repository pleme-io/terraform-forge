use iac_forge::Backend;
use iac_forge::testing::noop;
use iac_forge::testing::test_provider;
use terraform_forge::{TerraformBackend, generate_resource_from_ir, to_go_public_name};

const SDK: &str = "github.com/acme/sdk";

fn func_body<'a>(code: &'a str, name: &str) -> &'a str {
    let marker = format!(") {name}(ctx context.Context");
    let start = code
        .find(&marker)
        .unwrap_or_else(|| panic!("no func {name} in:\n{code}"));
    let rest = &code[start..];
    let end = rest[1..].find("\nfunc ").map_or(rest.len(), |i| i + 1);
    &rest[..end]
}

fn noop_go() -> String {
    to_go_public_name(noop::NOOP_API)
}

fn kept_go() -> String {
    to_go_public_name(noop::KEPT_API)
}

fn setter(go: &str) -> String {
    format!("body.Set{go}(")
}

#[test]
fn noop_marker_attribute_stays_in_schema_with_deprecation() {
    let code = generate_resource_from_ir(&noop::carried_resource(), SDK).go_code;
    let attr_start = code
        .find(&format!("\"{}\": schema.StringAttribute{{", noop::NOOP_CANONICAL))
        .expect("legacy_mode attribute emitted");
    let attr_block = &code[attr_start..attr_start + code[attr_start..].find("\n\t\t\t},").unwrap()];
    assert!(
        attr_block.contains(&format!("DeprecationMessage: \"{}\",", noop::message())),
        "{attr_block}"
    );
    assert!(noop::message().contains(noop::NOTE));
    assert!(attr_block.contains("Optional: true,"), "{attr_block}");
    assert!(!attr_block.contains("Required: true,"), "{attr_block}");
    assert!(!attr_block.contains("RequiresReplace"), "{attr_block}");
    assert!(attr_block.contains(noop::NOTE), "{attr_block}");
    assert!(
        code.contains(&format!("`tfsdk:\"{}\"`", noop::NOOP_CANONICAL)),
        "model struct keeps legacy_mode"
    );
}

#[test]
fn noop_marker_value_never_sent_in_create_or_update() {
    let code = generate_resource_from_ir(&noop::carried_resource(), SDK).go_code;
    for f in ["Create", "Update"] {
        let body = func_body(&code, f);
        assert!(!body.contains(&setter(&noop_go())), "{f} sends noop:\n{body}");
        assert!(body.contains(&setter(&kept_go())), "{f} drops kept field:\n{body}");
    }
}

#[test]
fn noop_marker_never_read_back() {
    let code = generate_resource_from_ir(&noop::carried_resource(), SDK).go_code;
    let read = func_body(&code, "readResource");
    assert!(!read.contains(&format!("state.{} =", noop_go())), "{read}");
    assert!(!read.contains(noop::NOOP_READ_PATH), "{read}");
}

#[test]
fn noop_marker_old_resource_still_sends_field() {
    let code = generate_resource_from_ir(&noop::old_resource(), SDK).go_code;
    assert!(!code.contains("DeprecationMessage"));
    for f in ["Create", "Update"] {
        let body = func_body(&code, f);
        assert!(body.contains(&setter(&noop_go())), "{f} lost field:\n{body}");
    }
    let read = func_body(&code, "readResource");
    assert!(read.contains(noop::NOOP_READ_PATH), "{read}");
}

#[test]
fn noop_marker_backend_artifact_carries_deprecation() {
    let backend = TerraformBackend::new(SDK);
    let provider = test_provider("acme");
    let artifacts = backend
        .generate_resource(&noop::carried_resource(), &provider)
        .expect("backend resource");
    let code = &artifacts[0].content;
    assert!(code.contains(&format!("\"{}\":", noop::NOOP_CANONICAL)));
    assert!(code.contains(&format!("DeprecationMessage: \"{}\",", noop::message())));
    assert!(!code.contains(noop::NOOP_READ_PATH));
}

fn spec_direct(api: &openapi_forge::Spec) -> String {
    let spec: terraform_forge::ResourceSpec =
        toml::from_str(noop::RESOURCE_TOML).expect("fixture resource toml");
    terraform_forge::generate_resource(&spec, api, &terraform_forge::ProviderDefaults::default(), SDK)
        .expect("spec-direct resource")
        .go_code
}

fn spec_direct_ds(api: &openapi_forge::Spec) -> String {
    let spec: terraform_forge::DataSourceSpec =
        toml::from_str(noop::DATA_SOURCE_TOML).expect("fixture data source toml");
    terraform_forge::generate_datasource(&spec, api, &terraform_forge::ProviderDefaults::default(), SDK)
        .expect("spec-direct data source")
        .go_code
}

#[test]
fn noop_marker_spec_direct_resource_keeps_deprecates_and_never_sends() {
    let code = spec_direct(&noop::carried_spec());
    assert!(code.contains(&format!("\"{}\": schema.StringAttribute{{", noop::NOOP_CANONICAL)));
    assert!(code.contains(&format!("DeprecationMessage: \"{}\",", noop::message())));
    for f in ["Create", "Update"] {
        let body = func_body(&code, f);
        assert!(!body.contains(&setter(&noop_go())), "{f} sends noop:\n{body}");
        assert!(body.contains(&setter(&kept_go())), "{f} drops kept field:\n{body}");
    }
    let read = func_body(&code, "readResource");
    assert!(!read.contains(noop::NOOP_READ_PATH), "{read}");
}

#[test]
fn noop_marker_spec_direct_resource_without_removals_is_unchanged() {
    let code = spec_direct(&noop::old_spec());
    assert!(!code.contains("DeprecationMessage"));
    for f in ["Create", "Update"] {
        assert!(func_body(&code, f).contains(&setter(&noop_go())));
    }
    assert!(func_body(&code, "readResource").contains(noop::NOOP_READ_PATH));
}

#[test]
fn noop_marker_spec_direct_data_source_keeps_and_deprecates() {
    let code = spec_direct_ds(&noop::carried_spec());
    assert!(code.contains(&format!("\"{}\":", noop::NOOP_DS_CANONICAL)));
    assert!(code.contains(&format!("DeprecationMessage: \"{}\",", noop::message())));
    let old = spec_direct_ds(&noop::old_spec());
    assert!(!old.contains("DeprecationMessage"));
}
