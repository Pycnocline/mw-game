use std::sync::Arc;

/// 一条回执的内容：每玩家独有的头部，加可以在玩家之间共享的不可变回复体。
#[derive(Debug, PartialEq, Eq)]
pub struct Payload {
    head: Vec<u8>,
    body: Arc<[u8]>,
}

impl Payload {
    /// 头部加共享回复体。
    pub fn shared(head: Vec<u8>, body: Arc<[u8]>) -> Self {
        Self { head, body }
    }
    /// 只有头部、没有共享回复体。
    pub fn plain(bytes: Vec<u8>) -> Self {
        Self::shared(bytes, Arc::from(Vec::new()))
    }
    /// 每玩家独有的部分。
    pub fn head(&self) -> &[u8] {
        &self.head
    }
    /// 可共享的回复体。
    pub fn body(&self) -> &Arc<[u8]> {
        &self.body
    }
    /// 头部与回复体连起来的字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        [self.head.as_slice(), &self.body].concat()
    }
}

/// 重放时拿到的回执。持有载荷的引用，回执被淘汰后这份引用仍然有效。
#[derive(Clone, Debug)]
pub struct Receipt(pub(crate) Arc<Payload>);

impl Receipt {
    /// 每玩家独有的部分。
    pub fn head(&self) -> &[u8] {
        self.0.head()
    }
    /// 可共享的回复体。
    pub fn body(&self) -> &Arc<[u8]> {
        self.0.body()
    }
    /// 头部与回复体连起来的字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        self.0.to_bytes()
    }
}

impl PartialEq for Receipt {
    fn eq(&self, other: &Self) -> bool {
        self.to_bytes() == other.to_bytes()
    }
}
impl Eq for Receipt {}
impl From<&[u8]> for Receipt {
    fn from(bytes: &[u8]) -> Self {
        Self(Arc::new(Payload::plain(bytes.to_vec())))
    }
}
