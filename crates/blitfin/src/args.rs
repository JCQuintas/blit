// A page has nowhere to say this.
#[cfg_attr(target_arch = "wasm32", expect(dead_code))]
pub const USAGE: &str = "usage: blitfin [--server <address> --user <name>] [--item <part of its name>] [--max-bitrate <bits per second>]
    without --server and --user, the server and the user of last time, or a form to sign in
    without --item, what the server has is shown to pick from; with it, that is played at once
    the password is read from the environment variable BLITFIN_PASSWORD; it is needed the
    first time, after which the sign-in is kept
for a scripted run: --check <seconds> [--shot <png>] [--keys \"<keys>\"]
to play a file or an address without a server, use blit";

/// Which server, as whom, and what to play from it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ServerArgs {
    /// The server's address and the user's name. Without them, those of last time.
    pub who: Option<(String, String)>,
    /// Only needed while no sign-in is kept for this user, or the kept one is refused.
    pub password: Option<String>,
    /// Part of the name of what to play at once. Without it, the grid is shown.
    pub item: Option<String>,
    pub max_bitrate: Option<u32>,
}

impl ServerArgs {
    /// `password` is what the environment holds for it. It is not taken from the command line,
    /// where every other program on the machine could read it.
    pub fn parse(args: &[String], password: Option<String>) -> Result<Self, String> {
        let (mut address, mut user, mut item, mut max_bitrate) = (None, None, None, None);
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = |what: &str| {
                args.next()
                    .cloned()
                    .ok_or_else(|| format!("{arg} needs {what}"))
            };
            match arg.as_str() {
                "--server" => address = Some(value("an address")?),
                "--user" => user = Some(value("a name")?),
                "--item" => item = Some(value("part of a name")?),
                "--max-bitrate" => {
                    let bits = value("a number of bits per second")?;
                    let bits = bits
                        .parse::<u32>()
                        .map_err(|_| format!("--max-bitrate: {bits:?} is not a number"))?;
                    max_bitrate = Some(bits);
                }
                _ if arg.starts_with("--") => return Err(format!("unknown option {arg}")),
                _ => return Err(format!("unexpected argument {arg:?}")),
            }
        }
        let who = match (address, user) {
            (Some(address), Some(user)) => Some((address, user)),
            (None, None) => None,
            (Some(_), None) => return Err("--server needs --user".to_owned()),
            (None, Some(_)) => return Err("--user needs --server".to_owned()),
        };
        Ok(Self {
            who,
            password,
            item,
            max_bitrate,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str], password: Option<&str>) -> Result<ServerArgs, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        ServerArgs::parse(&args, password.map(str::to_owned))
    }

    #[test]
    fn a_server_needs_a_user_and_takes_the_password_from_the_environment() {
        let server = ["--server", "http://127.0.0.1:8096", "--user", "someone"];
        let all = [&server[..], &["--item", "4K", "--max-bitrate", "1000000"]].concat();
        assert_eq!(
            parse(&all, Some("secret")),
            Ok(ServerArgs {
                who: Some(("http://127.0.0.1:8096".into(), "someone".into())),
                password: Some("secret".into()),
                item: Some("4K".into()),
                max_bitrate: Some(1_000_000),
            })
        );
        // Without one it is up to a kept sign-in.
        assert_eq!(parse(&server, None).map(|args| args.password), Ok(None));
        assert!(
            parse(&server[..2], Some("secret")).is_err_and(|problem| problem.contains("--user"))
        );
        assert!(parse(&server[2..], None).is_err_and(|problem| problem.contains("--server")));
        // Neither: the server and the user of last time.
        assert_eq!(parse(&[], None).map(|args| args.who), Ok(None));
        assert_eq!(
            parse(&["--item", "4K"], None).map(|args| (args.who, args.item)),
            Ok((None, Some("4K".into())))
        );
    }

    #[test]
    fn nonsense_is_refused() {
        for args in [
            &["--server"][..],
            &["--password", "x"],
            &["--max-bitrate", "fast"],
            &["a-file.mkv"],
        ] {
            assert!(parse(args, Some("secret")).is_err(), "{args:?}");
        }
    }
}
