import type { Row } from "../explorerRows";

export type SymRowData = Extract<Row, { t: "sym" }>;
export type NodeRowData = Extract<Row, { t: "node" }>;
export type ArticleRowData = Extract<Row, { t: "article" }>;
export type InfoRowData = Extract<Row, { t: "info" }>;
