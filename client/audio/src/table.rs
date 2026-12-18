//! 音效名到文件的对应。资源包里的 `sounds.txt`，每行 `音效名 = 文件1, 文件2`，`#` 开头是注释。
//! 同一个名字多个文件时轮流或随机选一个，听起来不单调。

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct SoundTable {
    files: BTreeMap<String, Vec<String>>,
}

impl SoundTable {
    pub fn parse(text: &str) -> Self {
        let mut files = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            let Some((key, list)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
                continue;
            };
            let list: Vec<String> = list
                .split(',')
                .map(|f| f.trim().to_string())
                .filter(|f| !f.is_empty())
                .collect();
            if !list.is_empty() {
                files.insert(key.trim().to_string(), list);
            }
        }
        Self { files }
    }

    /// 某个音效名的文件。找不到时去掉最后一段再找：`step.stone` 没有就找 `step`。
    pub fn files(&self, key: &str) -> Option<&[String]> {
        let mut k = key;
        loop {
            if let Some(f) = self.files.get(k) {
                return Some(f);
            }
            k = k.rsplit_once('.')?.0;
        }
    }

    /// 在多个文件里按序号轮流取一个。
    pub fn pick(&self, key: &str, n: usize) -> Option<&str> {
        let list = self.files(key)?;
        list.get(n % list.len()).map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}
