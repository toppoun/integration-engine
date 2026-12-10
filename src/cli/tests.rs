use clap::Parser;

use super::*;

const ID: &str = "0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a";
/// Stands in for a secret typed in the wrong place.
const SECRET: &str =
    "ie_0190f6a8-4b6e-7c3d-8b1a-2f3e4d5c6b7a_c2VjcmV0LXNlY3JldC1zZWNyZXQtc2VjcmV0LXNlY3I";

fn error(args: &[&str]) -> clap::Error {
    Cli::try_parse_from(["ie"].iter().chain(args))
        .map(|_| ())
        .unwrap_err()
}

/// Every kind of usage error whose clap message quotes what was typed: the diagnostic names the
/// argument by its definition, says what is wrong, and repeats nothing typed. Each case gives
/// what clap's own message quotes.
#[test]
fn usage_errors_never_repeat_what_was_typed() {
    let name = format!("a\u{7}{SECRET}");
    let flag = format!("--{SECRET}");
    let cases: &[(&[&str], ErrorKind, &str, &str)] = &[
        (
            &["api-key", "revoke", SECRET],
            ErrorKind::ValueValidation,
            "error: invalid value for '<ID>': API key ID must be an RFC 9562 UUID version 7\n",
            SECRET,
        ),
        (
            &["api-key", "grant", ID, SECRET, "read"],
            ErrorKind::ValueValidation,
            "error: invalid value for '<CONNECTION_ID>': connection ID must be",
            SECRET,
        ),
        (
            &["api-key", "grant", ID, ID, SECRET],
            ErrorKind::ValueValidation,
            "error: invalid value for '<PERMISSIONS>...': unknown permission\n",
            SECRET,
        ),
        (
            &["api-key", "create", "--name", &name],
            ErrorKind::ValueValidation,
            "error: invalid value for '--name <NAME>': API key name must not contain control",
            SECRET,
        ),
        (
            &["api-key", "create", "--name", "n", "--expires-at", SECRET],
            ErrorKind::ValueValidation,
            "error: invalid value for '--expires-at <EXPIRES_AT>': expires_at is not an RFC 3339",
            SECRET,
        ),
        (
            &["api-key", "create", "--name", "n", "--api-key", SECRET],
            ErrorKind::UnknownArgument,
            "error: unexpected argument\n\nUsage: ie api-key create",
            "--api-key",
        ),
        (
            &["api-key", "create", "--name", "n", SECRET],
            ErrorKind::UnknownArgument,
            "error: unexpected argument\n",
            SECRET,
        ),
        (
            &["api-key", "ungrant", ID, ID, "read", SECRET],
            ErrorKind::UnknownArgument,
            "error: unexpected argument\n",
            SECRET,
        ),
        (
            &["api-key", "create", "--name", "n", &flag],
            ErrorKind::UnknownArgument,
            "error: unexpected argument\n",
            SECRET,
        ),
        (
            &[SECRET],
            ErrorKind::InvalidSubcommand,
            "error: unrecognized subcommand\n\nUsage: ie <COMMAND>\n",
            SECRET,
        ),
        (
            &["api-key", SECRET],
            ErrorKind::InvalidSubcommand,
            "error: unrecognized subcommand\n",
            SECRET,
        ),
    ];
    for (args, kind, expected, echoed) in cases {
        let error = error(args);
        assert_eq!(error.kind(), *kind, "{args:?}");
        assert_eq!(error.exit_code(), 2, "{args:?}");
        // clap's own message repeats what was typed, so the checks below have something to catch.
        assert!(error.to_string().contains(echoed), "{args:?}: {error}");
        let message = usage_error(&error);
        assert!(message.starts_with(expected), "{args:?}: {message}");
        assert!(message.ends_with("\nFor more information, try '--help'.\n"));
        for typed in [*echoed, SECRET, "c2VjcmV0"] {
            assert!(!message.contains(typed), "{args:?}: {message}");
        }
    }
}

/// Errors that quote nothing typed keep naming what the command defines.
#[test]
fn usage_errors_name_the_defined_arguments() {
    let cases: &[(&[&str], &str)] = &[
        (
            &["api-key", "create"],
            "error: missing required arguments: --name <NAME>\n\nUsage: ie api-key create --name <NAME>\n",
        ),
        (
            &["api-key", "ungrant", ID, ID],
            "error: missing required arguments: <PERMISSION>\n",
        ),
        (
            &["api-key", "revoke"],
            "error: missing required arguments: <ID>\n",
        ),
        (
            &["api-key", "grant", ID, ID, "READ"],
            "error: invalid value for '<PERMISSIONS>...': unknown permission\n",
        ),
    ];
    for (args, expected) in cases {
        let error = error(args);
        assert_eq!(error.exit_code(), 2, "{args:?}");
        let message = usage_error(&error);
        assert!(message.starts_with(expected), "{args:?}: {message}");
    }
}

/// Help and version are not errors to rewrite: `parse` lets clap print them.
#[test]
fn help_and_version_are_left_to_clap() {
    for (args, kind) in [
        (&["--help"][..], ErrorKind::DisplayHelp),
        (&["api-key", "revoke", "--help"][..], ErrorKind::DisplayHelp),
        (&["--version"][..], ErrorKind::DisplayVersion),
        (
            &["api-key"][..],
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand,
        ),
    ] {
        assert_eq!(error(args).kind(), kind, "{args:?}");
    }
}
