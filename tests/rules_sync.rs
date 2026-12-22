use std::fs;
use std::process::Command;

fn quoted_items(block: &str) -> Vec<String> {
    block
        .lines()
        .filter_map(|l| {
            let t = l.trim().trim_start_matches('|').trim();
            let rest = t.strip_prefix('"')?;
            Some(rest.split_once('"')?.0.to_string())
        })
        .collect()
}

#[test]
fn rust_rules_match_site_data_ts_rules() {
    let src = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/site/src/data.ts")).unwrap();
    let u_block = &src[src.find("export type Rule =").unwrap()..];
    let union_rules = quoted_items(&u_block[..u_block.find(';').unwrap()]);
    let a_block = &src[src.find("export const rules: Rule[] = [").unwrap()..];
    let array_rules = quoted_items(&a_block[..a_block.find("];").unwrap()]);

    let out = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args(["law", "check-law", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let help = String::from_utf8(out.stdout).unwrap();
    let after = help.split("--rule").nth(1).unwrap();
    let p = after
        .split("[possible values: ")
        .nth(1)
        .unwrap()
        .split(']')
        .next()
        .unwrap();
    let cli_rules: Vec<String> = p.split(',').map(|s| s.trim().to_string()).collect();

    assert_eq!(cli_rules.len(), 13);
    assert_eq!(cli_rules, array_rules);
    assert_eq!(cli_rules, union_rules);
}
