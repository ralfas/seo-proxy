use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone)]
pub struct Rule {
    pub uri_pattern: String,
    pub selector: String,
    pub new_content: String,
}

#[derive(Deserialize, Clone)]
pub struct Config {
    pub rules: Vec<Rule>,
}