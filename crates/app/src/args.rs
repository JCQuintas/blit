use std::{path::PathBuf, time::Duration};
use url::Url;

pub const USAGE: &str = "usage:
  blitfin <file or address>
  blitfin --server <address> --user <name> [--item <part of its name>] [--max-bitrate <bits per second>]
      the password is read from the environment variable BLITFIN_PASSWORD
either way, for a scripted run: --check <seconds> [--shot <png>]";

/// What to play.
pub enum What {
    /// A file or an address, as it is.
    Direct(Url),
    /// Something from a Jellyfin server.
    Server(ServerArgs),
}

pub struct ServerArgs {
    pub address: String,
    pub user: String,
    pub password: String,
    /// Part of the name of what to play. Without it, the first movie or episode by name.
    pub item: Option<String>,
    pub max_bitrate: Option<u32>,
}

pub struct Args {
    pub what: What,
    /// Play this long without sound, report, and exit.
    pub check: Option<Duration>,
    /// With `check`: where to save a picture of the window.
    pub shot: Option<PathBuf>,
}

impl Args {
    /// `password` is what the environment holds for it. It is not taken from the command line,
    /// where every other program on the machine could read it.
    pub fn parse(
        mut args: impl Iterator<Item = String>,
        password: Option<String>,
    ) -> Result<Self, String> {
        let (mut direct, mut server, mut user, mut item) = (None, None, None, None);
        let (mut max_bitrate, mut check, mut shot) = (None, None, None);
        while let Some(arg) = args.next() {
            let mut value = |what: &str| args.next().ok_or(format!("{arg} needs {what}"));
            match arg.as_str() {
                "--server" => server = Some(value("an address")?),
                "--user" => user = Some(value("a name")?),
                "--item" => item = Some(value("part of a name")?),
                "--max-bitrate" => {
                    let bits = value("a number of bits per second")?;
                    max_bitrate = Some(
                        bits.parse::<u32>()
                            .map_err(|_| format!("--max-bitrate: {bits:?} is not a number"))?,
                    );
                }
                "--check" => {
                    let seconds = value("a number of seconds")?.parse::<f64>().ok();
                    let seconds = seconds.filter(|seconds| seconds.is_finite() && *seconds > 0.);
                    check = Some(Duration::from_secs_f64(
                        seconds.ok_or("--check needs a number of seconds")?,
                    ));
                }
                "--shot" => shot = Some(PathBuf::from(value("a file name")?)),
                _ if arg.starts_with("--") => return Err(format!("unknown option {arg}")),
                _ if direct.is_none() => direct = Some(arg),
                _ => return Err(format!("unexpected argument {arg:?}")),
            }
        }
        let what = match (direct, server) {
            (Some(direct), None) => What::Direct(source(&direct)?),
            (None, Some(address)) => What::Server(ServerArgs {
                address,
                user: user.ok_or("--server needs --user")?,
                password: password.ok_or("--server needs the password in BLITFIN_PASSWORD")?,
                item,
                max_bitrate,
            }),
            (None, None) => return Err("nothing to play".to_owned()),
            (Some(_), Some(_)) => return Err("either a file or address, or --server".to_owned()),
        };
        Ok(Self { what, check, shot })
    }
}

/// An address as it is, anything else as a file.
fn source(arg: &str) -> Result<Url, String> {
    if let Ok(url) = Url::parse(arg)
        && matches!(url.scheme(), "http" | "https" | "file")
    {
        return Ok(url);
    }
    let path = std::fs::canonicalize(arg).map_err(|error| format!("{arg}: {error}"))?;
    Url::from_file_path(&path).map_err(|()| format!("{arg}: not a usable path"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str], password: Option<&str>) -> Result<Args, String> {
        Args::parse(
            args.iter().map(|arg| (*arg).to_owned()),
            password.map(str::to_owned),
        )
    }

    #[test]
    fn an_address_is_played_as_it_is() {
        let args = parse(&["https://example.test/a.mkv", "--check", "2.5"], None).unwrap();
        assert!(
            matches!(&args.what, What::Direct(url) if url.as_str() == "https://example.test/a.mkv")
        );
        assert_eq!(args.check, Some(Duration::from_millis(2500)));
    }

    #[test]
    fn a_server_needs_a_user_and_a_password_from_the_environment() {
        let server = ["--server", "http://127.0.0.1:8096", "--user", "someone"];
        let args = parse(
            &[&server[..], &["--item", "4K", "--max-bitrate", "1000000"]].concat(),
            Some("secret"),
        )
        .unwrap();
        let What::Server(args) = args.what else {
            panic!("not a server")
        };
        assert_eq!(
            (
                args.address.as_str(),
                args.user.as_str(),
                args.password.as_str()
            ),
            ("http://127.0.0.1:8096", "someone", "secret")
        );
        assert_eq!(
            (args.item.as_deref(), args.max_bitrate),
            (Some("4K"), Some(1_000_000))
        );

        assert!(parse(&server, None).is_err_and(|problem| problem.contains("BLITFIN_PASSWORD")));
        assert!(
            parse(&server[..2], Some("secret")).is_err_and(|problem| problem.contains("--user"))
        );
    }

    #[test]
    fn nonsense_is_refused() {
        for args in [
            &[][..],
            &["--check"],
            &["--check", "soon"],
            &["a", "b"],
            &["--password", "x"],
            &["a", "--server", "b"],
        ] {
            assert!(parse(args, Some("secret")).is_err(), "{args:?}");
        }
    }
}
