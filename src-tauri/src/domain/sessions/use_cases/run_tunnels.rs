use std::sync::Arc;

use async_trait::async_trait;

use crate::hosts::model::host::Tunnel;
use crate::sessions::model::tunnel::check;
use crate::sessions::ports::primary::RunTunnels;
use crate::sessions::ports::secondary::TunnelEngine;

/// `C`: what an SSH connection is.
pub struct SessionTunnels<C> {
    pub engine: Arc<dyn TunnelEngine<C>>,
}

#[async_trait]
impl<C> RunTunnels for SessionTunnels<C> {
    async fn start(&self, group: &str, owner: &str, tunnel: Tunnel) -> Result<(), String> {
        check(group, &tunnel)?;
        self.engine.start(group, owner, tunnel).await;
        Ok(())
    }

    async fn stop(&self, group: &str, id: &str) {
        self.engine.stop(group, id).await;
    }

    async fn close(&self, group: &str) {
        self.engine.close(group).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosts::model::host::TunnelKind;
    use crate::memory::sessions::MemoryTunnels;

    #[tokio::test]
    async fn a_malformed_tunnel_never_reaches_the_engine() {
        let engine = MemoryTunnels::default();
        let tunnels = SessionTunnels { engine: Arc::new(engine.clone()) };
        let proxy = Tunnel { id: "t1".into(), kind: TunnelKind::Socks, listen_port: 1080, ..Tunnel::default() };
        assert!(tunnels.start("tab-1", "web", Tunnel { listen_port: 0, ..proxy.clone() }).await.is_err());
        assert!(engine.asked().is_empty());
        tunnels.start("tab-1", "web", proxy).await.unwrap();
        tunnels.stop("tab-1", "t1").await;
        tunnels.close("tab-1").await;
        assert_eq!(engine.asked(), ["start t1 in tab-1 of web", "stop t1 in tab-1", "close tab-1"]);
    }
}
