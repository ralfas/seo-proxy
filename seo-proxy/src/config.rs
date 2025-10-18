use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone)]
pub struct Rule {
    pub uri_pattern: String,
    pub selector: String,
    pub new_content: String,
}

#[derive(Deserialize)]
pub struct Config {
    #[serde(rename = "rule")]
    pub rules: Vec<Rule>,
}