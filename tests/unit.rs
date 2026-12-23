//! Registration of the unit test modules under `tests/unit/`.

#![allow(dead_code)]

#[path = "../src/aggregate.rs"]
mod aggregate;
#[path = "../src/api.rs"]
mod api;
#[path = "../src/cli.rs"]
mod cli;
#[path = "../src/error.rs"]
mod error;
#[path = "../src/output.rs"]
mod output;
#[path = "../src/query.rs"]
mod query;
#[path = "../src/svg/mod.rs"]
mod svg;
#[path = "../src/themes.rs"]
mod themes;
#[path = "../src/types.rs"]
mod types;

#[path = "unit/aggregate.rs"]
mod aggregate_test;
#[path = "unit/api.rs"]
mod api_test;
#[path = "unit/cli.rs"]
mod cli_test;
#[path = "unit/output.rs"]
mod output_test;
#[path = "unit/query.rs"]
mod query_test;
#[path = "unit/svg.rs"]
mod svg_test;
#[path = "unit/themes.rs"]
mod themes_test;
