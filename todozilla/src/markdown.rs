pub struct MarkdownDocument {
    headings: Vec<String>
}

//ASSUMPTION: the text is LF instead of CRLF
impl MarkdownDocument {
    pub fn from(md: &str) -> MarkdownDocument {
        Self {
            headings: md.split("\n# ").map(|i| i.to_string()).collect()
        }
    }

    //ASSUMPTION: the file can't start with the contents of <title>
    pub fn find_heading(&self, title: &str) -> Option<String>{
        self.headings.iter().filter(|i| i.trim_prefix("# ").starts_with(&format!("{title}\n" )) || *i == title).nth(0).cloned()
    }
    
    //ASSUMPTION: the file can't start with the contents of <title>
    pub fn empty_heading(&mut self, title: &str) -> bool{
        let h = self.headings.iter_mut().filter(|i| i.trim_prefix("# ").starts_with(&format!("{title}\n")) || *i == title).nth(0);

        match h {
            Some(v) => {
                *v = if v.starts_with("# ") {
                    format!("# {title}\n\n")
                } else {
                    format!("{title}\n\n")
                };
                true
            },
            None => false
        }
    }

    pub fn stringify(&self) -> String {
        self.headings.join("\n# ")
    }
}
