use crate::data;
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::{io, mem, ptr};
use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};
use windows_sys::{
    Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            SECURITY_ATTRIBUTES,
        },
    },
    core::w,
};

fn pipe_name() -> Result<String> {
    // Separate simultaneous logins. Access control is enforced by the pipe ACL, not its name.
    let digest = Sha256::digest(data::storage_dir()?.as_os_str().as_encoded_bytes());
    let profile = u64::from_be_bytes(digest[..8].try_into().unwrap());
    Ok(format!(r"\\.\pipe\origins-desk-view-{profile:016x}"))
}

fn create(name: &str, first: bool) -> io::Result<NamedPipeServer> {
    // The Windows default pipe ACL also grants read access to Everyone. Restrict it
    // to the owner, since the view includes unsaved drafts and search text.
    let mut attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    // SAFETY: the string is NUL-terminated, attrs lives through CreateNamedPipeW,
    // and the descriptor allocated by Windows is freed once even on bind failure.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("D:P(A;;GA;;;OW)"),
            SDDL_REVISION_1,
            &mut attrs.lpSecurityDescriptor,
            ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let pipe = ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .access_inbound(false)
            .create_with_security_attributes_raw(name, ptr::from_mut(&mut attrs).cast());
        LocalFree(attrs.lpSecurityDescriptor);
        pipe
    }
}

pub(super) struct Listener {
    name: String,
    next: NamedPipeServer,
}

impl Listener {
    pub(super) fn bind() -> Result<Self> {
        let name = pipe_name()?;
        Ok(Self {
            next: create(&name, true)?,
            name,
        })
    }

    pub(super) async fn accept(&mut self) -> Result<NamedPipeServer> {
        self.next.connect().await?;
        let next = create(&self.name, false)?;
        Ok(mem::replace(&mut self.next, next))
    }
}

pub(super) async fn connect() -> Result<NamedPipeClient> {
    Ok(ClientOptions::new().write(false).open(pipe_name()?)?)
}

#[cfg(test)]
#[test]
fn consecutive_view_requests_receive_separate_snapshots() -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let name = format!("{}-test-{}", pipe_name()?, std::process::id());
            let mut listener = Listener {
                next: create(&name, true)?,
                name: name.clone(),
            };
            for snapshot in ["Cards", "Matches"] {
                let mut client = ClientOptions::new().write(false).open(&name)?;
                let mut server = listener.accept().await?;
                server.write_all(snapshot.as_bytes()).await?;
                drop(server);
                let mut received = String::new();
                client.read_to_string(&mut received).await?;
                assert_eq!(received, snapshot);
            }
            Ok(())
        })
}
