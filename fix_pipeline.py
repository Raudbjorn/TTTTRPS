import re

with open("src/core/search_pipeline.rs", "r") as f:
    content = f.read()

# Replace imports
content = content.replace("use meilisearch_lib::{Meilisearch, SearchQuery, Settings};", 
    "use crate::core::wilysearch::engine::Engine;\n"
    "use crate::core::wilysearch::traits::{Documents, Indexes, Search, SettingsApi};\n"
    "use crate::core::wilysearch::types::{AddDocumentsQuery, CreateIndexRequest, SearchRequest, Settings as WilySettings};\n"
    "use crate::core::wilysearch::error::Error as WilySearchError;"
)

# Replace &Meilisearch parameter
content = content.replace("&Meilisearch", "&Engine")

with open("src/core/search_pipeline.rs", "w") as f:
    f.write(content)

