use egui::{Pos2, Rect};
use serde::{Deserialize, Serialize};

use crate::model::element::{ColorRgba, Element};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StencilCategory {
    DataStorage,
    ComputeSystems,
    CloudNetwork,
    UsersActors,
    FlowchartNotes,
}

impl StencilCategory {
    pub const ALL: &'static [StencilCategory] = &[
        StencilCategory::DataStorage,
        StencilCategory::ComputeSystems,
        StencilCategory::CloudNetwork,
        StencilCategory::UsersActors,
        StencilCategory::FlowchartNotes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            StencilCategory::DataStorage => "Data & Storage",
            StencilCategory::ComputeSystems => "Compute & Systems",
            StencilCategory::CloudNetwork => "Cloud & Network",
            StencilCategory::UsersActors => "Users & Actors",
            StencilCategory::FlowchartNotes => "Flowchart & Notes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StencilKind {
    // Data & Storage
    Database,
    ReplicatedDb,
    Cache,
    ObjectStorage,
    MessageQueue,
    EventStream,
    DataWarehouse,
    // Compute & Systems
    Server,
    Microservice,
    LoadBalancer,
    ApiGateway,
    WorkerFunction,
    Firewall,
    BrowserWindow,
    MobileApp,
    TerminalCli,
    // Cloud & Network
    Cloud,
    InternetGlobe,
    Cdn,
    RouterSwitch,
    VpcFrame,
    // Users & Actors
    UserPerson,
    TeamGroup,
    BotService,
    // Flowchart & Notes
    StickyNote,
    DocumentPage,
    SpeechCallout,
    TerminatorPill,
    Subprocess,
    SectionFrame,
}

pub struct StencilMeta {
    pub name: &'static str,
    pub category: StencilCategory,
    pub keywords: &'static [&'static str],
    pub default_width: f32,
    pub default_height: f32,
    pub default_label: &'static str,
    pub default_fill: Option<ColorRgba>,
    /// Where to place the label relative to the stencil rect (y fraction 0..1; >1 places below)
    pub label_y_ratio: f32,
}

/// Normalized vector primitive (coordinates in `[0.0, 1.0]` inside the element's local rect).
#[derive(Debug, Clone)]
pub enum StencilPrim {
    Rect { x: f32, y: f32, w: f32, h: f32, rounded: bool, filled: bool },
    Ellipse { cx: f32, cy: f32, rx: f32, ry: f32, filled: bool },
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
    Polygon { pts: Vec<[f32; 2]>, filled: bool },
    Polyline { pts: Vec<[f32; 2]> },
    /// Elliptical arc sampled cleanly from start_deg to end_deg
    Arc { cx: f32, cy: f32, rx: f32, ry: f32, start_deg: f32, end_deg: f32 },
}

impl StencilKind {
    pub const ALL: &'static [StencilKind] = &[
        // Data & Storage
        StencilKind::Database,
        StencilKind::ReplicatedDb,
        StencilKind::Cache,
        StencilKind::ObjectStorage,
        StencilKind::MessageQueue,
        StencilKind::EventStream,
        StencilKind::DataWarehouse,
        // Compute & Systems
        StencilKind::Server,
        StencilKind::Microservice,
        StencilKind::LoadBalancer,
        StencilKind::ApiGateway,
        StencilKind::WorkerFunction,
        StencilKind::Firewall,
        StencilKind::BrowserWindow,
        StencilKind::MobileApp,
        StencilKind::TerminalCli,
        // Cloud & Network
        StencilKind::Cloud,
        StencilKind::InternetGlobe,
        StencilKind::Cdn,
        StencilKind::RouterSwitch,
        StencilKind::VpcFrame,
        // Users & Actors
        StencilKind::UserPerson,
        StencilKind::TeamGroup,
        StencilKind::BotService,
        // Flowchart & Notes
        StencilKind::StickyNote,
        StencilKind::DocumentPage,
        StencilKind::SpeechCallout,
        StencilKind::TerminatorPill,
        StencilKind::Subprocess,
        StencilKind::SectionFrame,
    ];

    pub fn meta(self) -> StencilMeta {
        use StencilCategory::*;
        match self {
            Self::Database => StencilMeta {
                name: "Database",
                category: DataStorage,
                keywords: &["db", "sql", "postgres", "mysql", "mongo", "cylinder", "storage"],
                default_width: 110.0,
                default_height: 120.0,
                default_label: "Database",
                default_fill: Some(ColorRgba::FILL_BLUE),
                label_y_ratio: 0.62,
            },
            Self::ReplicatedDb => StencilMeta {
                name: "DB Cluster",
                category: DataStorage,
                keywords: &["db", "database", "replica", "cluster", "shard", "primary"],
                default_width: 140.0,
                default_height: 120.0,
                default_label: "DB Cluster",
                default_fill: Some(ColorRgba::FILL_BLUE),
                label_y_ratio: 1.15,
            },
            Self::Cache => StencilMeta {
                name: "Cache / Redis",
                category: DataStorage,
                keywords: &["redis", "memcached", "memory", "fast", "kv", "cache"],
                default_width: 115.0,
                default_height: 105.0,
                default_label: "Cache",
                default_fill: Some(ColorRgba::FILL_RED),
                label_y_ratio: 1.15,
            },
            Self::ObjectStorage => StencilMeta {
                name: "Object Bucket",
                category: DataStorage,
                keywords: &["s3", "blob", "bucket", "storage", "files", "gcs"],
                default_width: 115.0,
                default_height: 110.0,
                default_label: "S3 Bucket",
                default_fill: Some(ColorRgba::FILL_GREEN),
                label_y_ratio: 0.62,
            },
            Self::MessageQueue => StencilMeta {
                name: "Message Queue",
                category: DataStorage,
                keywords: &["queue", "sqs", "rabbitmq", "broker", "mq", "async"],
                default_width: 150.0,
                default_height: 76.0,
                default_label: "Queue",
                default_fill: Some(ColorRgba::FILL_YELLOW),
                label_y_ratio: 1.22,
            },
            Self::EventStream => StencilMeta {
                name: "Event Stream",
                category: DataStorage,
                keywords: &["kafka", "stream", "log", "pubsub", "topic", "events"],
                default_width: 150.0,
                default_height: 82.0,
                default_label: "Event Stream",
                default_fill: Some(ColorRgba::FILL_PURPLE),
                label_y_ratio: 1.22,
            },
            Self::DataWarehouse => StencilMeta {
                name: "Data Warehouse",
                category: DataStorage,
                keywords: &["dw", "analytics", "snowflake", "bigquery", "olap", "db"],
                default_width: 130.0,
                default_height: 115.0,
                default_label: "Warehouse",
                default_fill: Some(ColorRgba::FILL_BLUE),
                label_y_ratio: 0.68,
            },
            Self::Server => StencilMeta {
                name: "Server",
                category: ComputeSystems,
                keywords: &["host", "vm", "ec2", "node", "backend", "machine", "rack"],
                default_width: 105.0,
                default_height: 130.0,
                default_label: "Server",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 1.15,
            },
            Self::Microservice => StencilMeta {
                name: "Microservice",
                category: ComputeSystems,
                keywords: &["service", "container", "docker", "k8s", "pod", "hex"],
                default_width: 135.0,
                default_height: 110.0,
                default_label: "Service",
                default_fill: Some(ColorRgba::FILL_GREEN),
                label_y_ratio: 0.50,
            },
            Self::LoadBalancer => StencilMeta {
                name: "Load Balancer",
                category: ComputeSystems,
                keywords: &["lb", "alb", "nginx", "proxy", "traffic", "balance"],
                default_width: 120.0,
                default_height: 105.0,
                default_label: "Load Balancer",
                default_fill: Some(ColorRgba::FILL_PURPLE),
                label_y_ratio: 1.16,
            },
            Self::ApiGateway => StencilMeta {
                name: "API Gateway",
                category: ComputeSystems,
                keywords: &["api", "gateway", "rest", "graphql", "ingress", "edge"],
                default_width: 135.0,
                default_height: 105.0,
                default_label: "API Gateway",
                default_fill: Some(ColorRgba::FILL_YELLOW),
                label_y_ratio: 1.16,
            },
            Self::WorkerFunction => StencilMeta {
                name: "Serverless / Fn",
                category: ComputeSystems,
                keywords: &["lambda", "worker", "function", "serverless", "job", "cron"],
                default_width: 115.0,
                default_height: 105.0,
                default_label: "Worker Fn",
                default_fill: Some(ColorRgba::FILL_YELLOW),
                label_y_ratio: 1.16,
            },
            Self::Firewall => StencilMeta {
                name: "Firewall / WAF",
                category: ComputeSystems,
                keywords: &["security", "shield", "waf", "auth", "guard", "firewall"],
                default_width: 105.0,
                default_height: 115.0,
                default_label: "Firewall",
                default_fill: Some(ColorRgba::FILL_RED),
                label_y_ratio: 1.16,
            },
            Self::BrowserWindow => StencilMeta {
                name: "Web Browser",
                category: ComputeSystems,
                keywords: &["client", "frontend", "web", "ui", "window", "app"],
                default_width: 155.0,
                default_height: 112.0,
                default_label: "Web Client",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 0.62,
            },
            Self::MobileApp => StencilMeta {
                name: "Mobile App",
                category: ComputeSystems,
                keywords: &["phone", "ios", "android", "client", "device", "mobile"],
                default_width: 82.0,
                default_height: 134.0,
                default_label: "Mobile",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 0.50,
            },
            Self::TerminalCli => StencilMeta {
                name: "Terminal / CLI",
                category: ComputeSystems,
                keywords: &["cli", "shell", "bash", "console", "dev", "terminal"],
                default_width: 145.0,
                default_height: 102.0,
                default_label: "CLI",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 1.18,
            },
            Self::Cloud => StencilMeta {
                name: "Cloud",
                category: CloudNetwork,
                keywords: &["aws", "gcp", "azure", "cloud", "internet", "saas"],
                default_width: 165.0,
                default_height: 108.0,
                default_label: "Cloud",
                default_fill: Some(ColorRgba::FILL_BLUE),
                label_y_ratio: 0.56,
            },
            Self::InternetGlobe => StencilMeta {
                name: "Internet / DNS",
                category: CloudNetwork,
                keywords: &["web", "globe", "world", "dns", "network", "public"],
                default_width: 108.0,
                default_height: 108.0,
                default_label: "Internet",
                default_fill: Some(ColorRgba::FILL_BLUE),
                label_y_ratio: 1.16,
            },
            Self::Cdn => StencilMeta {
                name: "CDN / Edge",
                category: CloudNetwork,
                keywords: &["cdn", "cloudflare", "cloudfront", "edge", "cache"],
                default_width: 125.0,
                default_height: 105.0,
                default_label: "CDN",
                default_fill: Some(ColorRgba::FILL_GREEN),
                label_y_ratio: 1.16,
            },
            Self::RouterSwitch => StencilMeta {
                name: "Router / Switch",
                category: CloudNetwork,
                keywords: &["network", "router", "switch", "mesh", "packet"],
                default_width: 120.0,
                default_height: 92.0,
                default_label: "Router",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 1.18,
            },
            Self::VpcFrame => StencilMeta {
                name: "VPC / Subnet",
                category: CloudNetwork,
                keywords: &["vpc", "subnet", "region", "zone", "boundary", "group"],
                default_width: 260.0,
                default_height: 180.0,
                default_label: "VPC / Subnet",
                default_fill: Some(ColorRgba::TRANSPARENT),
                label_y_ratio: 0.09,
            },
            Self::UserPerson => StencilMeta {
                name: "User",
                category: UsersActors,
                keywords: &["person", "actor", "customer", "client", "human"],
                default_width: 84.0,
                default_height: 112.0,
                default_label: "User",
                default_fill: Some(ColorRgba::FILL_YELLOW),
                label_y_ratio: 1.16,
            },
            Self::TeamGroup => StencilMeta {
                name: "Team / Users",
                category: UsersActors,
                keywords: &["team", "group", "org", "people", "users"],
                default_width: 132.0,
                default_height: 108.0,
                default_label: "Users",
                default_fill: Some(ColorRgba::FILL_GREEN),
                label_y_ratio: 1.16,
            },
            Self::BotService => StencilMeta {
                name: "AI / Bot Agent",
                category: UsersActors,
                keywords: &["ai", "llm", "bot", "agent", "robot", "automation"],
                default_width: 105.0,
                default_height: 108.0,
                default_label: "Agent",
                default_fill: Some(ColorRgba::FILL_PURPLE),
                label_y_ratio: 1.16,
            },
            Self::StickyNote => StencilMeta {
                name: "Sticky Note",
                category: FlowchartNotes,
                keywords: &["note", "postit", "memo", "comment", "card"],
                default_width: 145.0,
                default_height: 135.0,
                default_label: "Note...",
                default_fill: Some(ColorRgba::FILL_YELLOW),
                label_y_ratio: 0.50,
            },
            Self::DocumentPage => StencilMeta {
                name: "Document",
                category: FlowchartNotes,
                keywords: &["doc", "file", "report", "spec", "page", "pdf"],
                default_width: 112.0,
                default_height: 135.0,
                default_label: "Document",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 0.54,
            },
            Self::SpeechCallout => StencilMeta {
                name: "Callout Bubble",
                category: FlowchartNotes,
                keywords: &["speech", "bubble", "comment", "tooltip", "callout"],
                default_width: 160.0,
                default_height: 112.0,
                default_label: "Comment",
                default_fill: Some(ColorRgba::FILL_BLUE),
                label_y_ratio: 0.42,
            },
            Self::TerminatorPill => StencilMeta {
                name: "Start / End",
                category: FlowchartNotes,
                keywords: &["start", "end", "pill", "stadium", "flowchart", "terminal"],
                default_width: 150.0,
                default_height: 68.0,
                default_label: "Start",
                default_fill: Some(ColorRgba::FILL_GREEN),
                label_y_ratio: 0.50,
            },
            Self::Subprocess => StencilMeta {
                name: "Subprocess",
                category: FlowchartNotes,
                keywords: &["process", "module", "flowchart", "routine", "step"],
                default_width: 155.0,
                default_height: 85.0,
                default_label: "Subprocess",
                default_fill: Some(ColorRgba::FILL_GRAY),
                label_y_ratio: 0.50,
            },
            Self::SectionFrame => StencilMeta {
                name: "Frame / Zone",
                category: FlowchartNotes,
                keywords: &["frame", "container", "group", "section", "box"],
                default_width: 280.0,
                default_height: 190.0,
                default_label: "Frame",
                default_fill: Some(ColorRgba::TRANSPARENT),
                label_y_ratio: 0.08,
            },
        }
    }

    /// Generates clean normalized `[0..1]` vector primitives for this stencil.
    pub fn primitives(self) -> Vec<StencilPrim> {
        use StencilPrim::*;
        match self {
            Self::Database => vec![
                // Filled body silhouette (polygon approximating cylinder)
                Polygon {
                    pts: cylinder_body_poly(0.08, 0.92, 0.16, 0.84, 0.12),
                    filled: true,
                },
                // Top ellipse cap
                Ellipse { cx: 0.5, cy: 0.16, rx: 0.42, ry: 0.12, filled: true },
                // Side walls
                Line { x1: 0.08, y1: 0.16, x2: 0.08, y2: 0.84 },
                Line { x1: 0.92, y1: 0.16, x2: 0.92, y2: 0.84 },
                // Decorative middle disk ridge
                Arc { cx: 0.5, cy: 0.42, rx: 0.42, ry: 0.10, start_deg: 0.0, end_deg: 180.0 },
                // Bottom curve
                Arc { cx: 0.5, cy: 0.84, rx: 0.42, ry: 0.12, start_deg: 0.0, end_deg: 180.0 },
            ],
            Self::ReplicatedDb => vec![
                // Back-right cylinder
                Polygon {
                    pts: cylinder_body_poly(0.32, 0.94, 0.14, 0.72, 0.10),
                    filled: true,
                },
                Ellipse { cx: 0.63, cy: 0.14, rx: 0.31, ry: 0.10, filled: true },
                Line { x1: 0.32, y1: 0.14, x2: 0.32, y2: 0.72 },
                Line { x1: 0.94, y1: 0.14, x2: 0.94, y2: 0.72 },
                Arc { cx: 0.63, cy: 0.72, rx: 0.31, ry: 0.10, start_deg: 0.0, end_deg: 180.0 },
                // Front-left cylinder
                Polygon {
                    pts: cylinder_body_poly(0.06, 0.68, 0.28, 0.88, 0.10),
                    filled: true,
                },
                Ellipse { cx: 0.37, cy: 0.28, rx: 0.31, ry: 0.10, filled: true },
                Line { x1: 0.06, y1: 0.28, x2: 0.06, y2: 0.88 },
                Line { x1: 0.68, y1: 0.28, x2: 0.68, y2: 0.88 },
                Arc { cx: 0.37, cy: 0.88, rx: 0.31, ry: 0.10, start_deg: 0.0, end_deg: 180.0 },
            ],
            Self::Cache => vec![
                Rect { x: 0.08, y: 0.08, w: 0.84, h: 0.84, rounded: true, filled: true },
                // Lightning bolt inside
                Polygon {
                    pts: vec![
                        [0.56, 0.18],
                        [0.32, 0.54],
                        [0.50, 0.54],
                        [0.42, 0.84],
                        [0.70, 0.45],
                        [0.52, 0.45],
                    ],
                    filled: false,
                },
            ],
            Self::ObjectStorage => vec![
                // Bucket trapezoid
                Polygon {
                    pts: vec![[0.14, 0.22], [0.86, 0.22], [0.76, 0.90], [0.24, 0.90]],
                    filled: true,
                },
                Ellipse { cx: 0.5, cy: 0.22, rx: 0.36, ry: 0.10, filled: true },
                // Handle arc
                Arc { cx: 0.5, cy: 0.22, rx: 0.26, ry: 0.18, start_deg: 180.0, end_deg: 360.0 },
            ],
            Self::MessageQueue => vec![
                Rect { x: 0.04, y: 0.16, w: 0.92, h: 0.68, rounded: true, filled: true },
                // Message dividers
                Line { x1: 0.26, y1: 0.16, x2: 0.26, y2: 0.84 },
                Line { x1: 0.48, y1: 0.16, x2: 0.48, y2: 0.84 },
                Line { x1: 0.70, y1: 0.16, x2: 0.70, y2: 0.84 },
                // Flow arrow on right slot
                Line { x1: 0.76, y1: 0.50, x2: 0.90, y2: 0.50 },
                Polyline { pts: vec![[0.84, 0.38], [0.90, 0.50], [0.84, 0.62]] },
            ],
            Self::EventStream => vec![
                Rect { x: 0.05, y: 0.14, w: 0.90, h: 0.20, rounded: true, filled: true },
                Rect { x: 0.05, y: 0.40, w: 0.90, h: 0.20, rounded: true, filled: true },
                Rect { x: 0.05, y: 0.66, w: 0.90, h: 0.20, rounded: true, filled: true },
                Line { x1: 0.32, y1: 0.14, x2: 0.32, y2: 0.34 },
                Line { x1: 0.64, y1: 0.14, x2: 0.64, y2: 0.34 },
                Line { x1: 0.44, y1: 0.40, x2: 0.44, y2: 0.60 },
                Line { x1: 0.76, y1: 0.40, x2: 0.76, y2: 0.60 },
                Line { x1: 0.28, y1: 0.66, x2: 0.28, y2: 0.86 },
                Line { x1: 0.58, y1: 0.66, x2: 0.58, y2: 0.86 },
            ],
            Self::DataWarehouse => vec![
                // Roof triangle + wide storage house
                Polygon {
                    pts: vec![[0.50, 0.06], [0.94, 0.32], [0.06, 0.32]],
                    filled: true,
                },
                Rect { x: 0.10, y: 0.32, w: 0.80, h: 0.62, rounded: false, filled: true },
                Line { x1: 0.10, y1: 0.52, x2: 0.90, y2: 0.52 },
                Line { x1: 0.36, y1: 0.32, x2: 0.36, y2: 0.52 },
                Line { x1: 0.64, y1: 0.32, x2: 0.64, y2: 0.52 },
            ],
            Self::Server => vec![
                Rect { x: 0.10, y: 0.06, w: 0.80, h: 0.26, rounded: true, filled: true },
                Rect { x: 0.10, y: 0.37, w: 0.80, h: 0.26, rounded: true, filled: true },
                Rect { x: 0.10, y: 0.68, w: 0.80, h: 0.26, rounded: true, filled: true },
                // Status LEDs & vent lines
                Ellipse { cx: 0.24, cy: 0.19, rx: 0.045, ry: 0.035, filled: false },
                Line { x1: 0.44, y1: 0.19, x2: 0.78, y2: 0.19 },
                Ellipse { cx: 0.24, cy: 0.50, rx: 0.045, ry: 0.035, filled: false },
                Line { x1: 0.44, y1: 0.50, x2: 0.78, y2: 0.50 },
                Ellipse { cx: 0.24, cy: 0.81, rx: 0.045, ry: 0.035, filled: false },
                Line { x1: 0.44, y1: 0.81, x2: 0.78, y2: 0.81 },
            ],
            Self::Microservice => vec![
                // Hexagon
                Polygon {
                    pts: vec![
                        [0.24, 0.08],
                        [0.76, 0.08],
                        [0.96, 0.50],
                        [0.76, 0.92],
                        [0.24, 0.92],
                        [0.04, 0.50],
                    ],
                    filled: true,
                },
            ],
            Self::LoadBalancer => vec![
                Ellipse { cx: 0.50, cy: 0.50, rx: 0.42, ry: 0.42, filled: true },
                // Incoming arrow -> split to 3 outgoing arrows
                Line { x1: 0.18, y1: 0.50, x2: 0.42, y2: 0.50 },
                Line { x1: 0.42, y1: 0.50, x2: 0.74, y2: 0.28 },
                Line { x1: 0.42, y1: 0.50, x2: 0.78, y2: 0.50 },
                Line { x1: 0.42, y1: 0.50, x2: 0.74, y2: 0.72 },
                Ellipse { cx: 0.42, cy: 0.50, rx: 0.05, ry: 0.05, filled: false },
            ],
            Self::ApiGateway => vec![
                Rect { x: 0.06, y: 0.10, w: 0.88, h: 0.80, rounded: true, filled: true },
                // Gate pillars & bidirectional arrows
                Line { x1: 0.26, y1: 0.24, x2: 0.26, y2: 0.76 },
                Line { x1: 0.74, y1: 0.24, x2: 0.74, y2: 0.76 },
                Line { x1: 0.34, y1: 0.40, x2: 0.66, y2: 0.40 },
                Polyline { pts: vec![[0.58, 0.32], [0.66, 0.40], [0.58, 0.48]] },
                Line { x1: 0.34, y1: 0.60, x2: 0.66, y2: 0.60 },
                Polyline { pts: vec![[0.42, 0.52], [0.34, 0.60], [0.42, 0.68]] },
            ],
            Self::WorkerFunction => vec![
                Rect { x: 0.08, y: 0.08, w: 0.84, h: 0.84, rounded: true, filled: true },
                // Lambda symbol
                Polyline { pts: vec![[0.32, 0.24], [0.44, 0.24], [0.68, 0.76]] },
                Line { x1: 0.50, y1: 0.46, x2: 0.32, y2: 0.76 },
            ],
            Self::Firewall => vec![
                // Shield polygon
                Polygon {
                    pts: vec![
                        [0.50, 0.06],
                        [0.90, 0.20],
                        [0.86, 0.58],
                        [0.50, 0.94],
                        [0.14, 0.58],
                        [0.10, 0.20],
                    ],
                    filled: true,
                },
                // Brick motif inside shield
                Line { x1: 0.22, y1: 0.40, x2: 0.78, y2: 0.40 },
                Line { x1: 0.26, y1: 0.58, x2: 0.74, y2: 0.58 },
                Line { x1: 0.50, y1: 0.24, x2: 0.50, y2: 0.40 },
                Line { x1: 0.38, y1: 0.40, x2: 0.38, y2: 0.58 },
                Line { x1: 0.62, y1: 0.40, x2: 0.62, y2: 0.58 },
            ],
            Self::BrowserWindow => vec![
                Rect { x: 0.04, y: 0.06, w: 0.92, h: 0.88, rounded: true, filled: true },
                Line { x1: 0.04, y1: 0.26, x2: 0.96, y2: 0.26 },
                Ellipse { cx: 0.14, cy: 0.16, rx: 0.03, ry: 0.04, filled: false },
                Ellipse { cx: 0.23, cy: 0.16, rx: 0.03, ry: 0.04, filled: false },
                Ellipse { cx: 0.32, cy: 0.16, rx: 0.03, ry: 0.04, filled: false },
            ],
            Self::MobileApp => vec![
                Rect { x: 0.10, y: 0.04, w: 0.80, h: 0.92, rounded: true, filled: true },
                Line { x1: 0.36, y1: 0.12, x2: 0.64, y2: 0.12 },
                Line { x1: 0.10, y1: 0.84, x2: 0.90, y2: 0.84 },
                Ellipse { cx: 0.50, cy: 0.90, rx: 0.05, ry: 0.03, filled: false },
            ],
            Self::TerminalCli => vec![
                Rect { x: 0.04, y: 0.08, w: 0.92, h: 0.84, rounded: true, filled: true },
                Line { x1: 0.04, y1: 0.26, x2: 0.96, y2: 0.26 },
                // >_ prompt
                Polyline { pts: vec![[0.18, 0.44], [0.34, 0.56], [0.18, 0.68]] },
                Line { x1: 0.42, y1: 0.68, x2: 0.64, y2: 0.68 },
            ],
            Self::Cloud => vec![
                Polygon {
                    pts: cloud_polygon(),
                    filled: true,
                },
            ],
            Self::InternetGlobe => vec![
                Ellipse { cx: 0.50, cy: 0.50, rx: 0.43, ry: 0.43, filled: true },
                Ellipse { cx: 0.50, cy: 0.50, rx: 0.20, ry: 0.43, filled: false },
                Line { x1: 0.07, y1: 0.50, x2: 0.93, y2: 0.50 },
                Arc { cx: 0.50, cy: 0.30, rx: 0.37, ry: 0.08, start_deg: 0.0, end_deg: 180.0 },
                Arc { cx: 0.50, cy: 0.70, rx: 0.37, ry: 0.08, start_deg: 180.0, end_deg: 360.0 },
            ],
            Self::Cdn => vec![
                Ellipse { cx: 0.50, cy: 0.50, rx: 0.18, ry: 0.20, filled: true },
                Ellipse { cx: 0.16, cy: 0.24, rx: 0.10, ry: 0.11, filled: true },
                Ellipse { cx: 0.84, cy: 0.24, rx: 0.10, ry: 0.11, filled: true },
                Ellipse { cx: 0.16, cy: 0.78, rx: 0.10, ry: 0.11, filled: true },
                Ellipse { cx: 0.84, cy: 0.78, rx: 0.10, ry: 0.11, filled: true },
                Line { x1: 0.25, y1: 0.31, x2: 0.36, y2: 0.39 },
                Line { x1: 0.75, y1: 0.31, x2: 0.64, y2: 0.39 },
                Line { x1: 0.25, y1: 0.70, x2: 0.36, y2: 0.61 },
                Line { x1: 0.75, y1: 0.70, x2: 0.64, y2: 0.61 },
            ],
            Self::RouterSwitch => vec![
                Ellipse { cx: 0.50, cy: 0.50, rx: 0.44, ry: 0.38, filled: true },
                Line { x1: 0.24, y1: 0.50, x2: 0.76, y2: 0.50 },
                Line { x1: 0.50, y1: 0.24, x2: 0.50, y2: 0.76 },
                Polyline { pts: vec![[0.68, 0.42], [0.76, 0.50], [0.68, 0.58]] },
                Polyline { pts: vec![[0.32, 0.42], [0.24, 0.50], [0.32, 0.58]] },
                Polyline { pts: vec![[0.42, 0.32], [0.50, 0.24], [0.58, 0.32]] },
                Polyline { pts: vec![[0.42, 0.68], [0.50, 0.76], [0.58, 0.68]] },
            ],
            Self::VpcFrame => vec![
                Rect { x: 0.02, y: 0.02, w: 0.96, h: 0.96, rounded: true, filled: true },
                Line { x1: 0.02, y1: 0.18, x2: 0.98, y2: 0.18 },
            ],
            Self::UserPerson => vec![
                Ellipse { cx: 0.50, cy: 0.24, rx: 0.20, ry: 0.17, filled: true },
                Polygon {
                    pts: vec![
                        [0.14, 0.92],
                        [0.18, 0.62],
                        [0.34, 0.48],
                        [0.66, 0.48],
                        [0.82, 0.62],
                        [0.86, 0.92],
                    ],
                    filled: true,
                },
            ],
            Self::TeamGroup => vec![
                // Left member
                Ellipse { cx: 0.26, cy: 0.30, rx: 0.12, ry: 0.14, filled: true },
                Arc { cx: 0.26, cy: 0.82, rx: 0.20, ry: 0.28, start_deg: 180.0, end_deg: 360.0 },
                // Right member
                Ellipse { cx: 0.74, cy: 0.30, rx: 0.12, ry: 0.14, filled: true },
                Arc { cx: 0.74, cy: 0.82, rx: 0.20, ry: 0.28, start_deg: 180.0, end_deg: 360.0 },
                // Center lead
                Ellipse { cx: 0.50, cy: 0.24, rx: 0.15, ry: 0.17, filled: true },
                Polygon {
                    pts: vec![
                        [0.24, 0.92],
                        [0.28, 0.62],
                        [0.40, 0.50],
                        [0.60, 0.50],
                        [0.72, 0.62],
                        [0.76, 0.92],
                    ],
                    filled: true,
                },
            ],
            Self::BotService => vec![
                // Antenna
                Line { x1: 0.50, y1: 0.06, x2: 0.50, y2: 0.22 },
                Ellipse { cx: 0.50, cy: 0.07, rx: 0.05, ry: 0.04, filled: true },
                // Head
                Rect { x: 0.14, y: 0.22, w: 0.72, h: 0.64, rounded: true, filled: true },
                // Eyes & mouth
                Ellipse { cx: 0.36, cy: 0.48, rx: 0.06, ry: 0.07, filled: false },
                Ellipse { cx: 0.64, cy: 0.48, rx: 0.06, ry: 0.07, filled: false },
                Line { x1: 0.34, y1: 0.70, x2: 0.66, y2: 0.70 },
            ],
            Self::StickyNote => vec![
                Polygon {
                    pts: vec![
                        [0.06, 0.06],
                        [0.94, 0.06],
                        [0.94, 0.76],
                        [0.74, 0.94],
                        [0.06, 0.94],
                    ],
                    filled: true,
                },
                Polyline { pts: vec![[0.74, 0.94], [0.74, 0.76], [0.94, 0.76]] },
            ],
            Self::DocumentPage => vec![
                Polygon {
                    pts: vec![
                        [0.10, 0.06],
                        [0.68, 0.06],
                        [0.90, 0.24],
                        [0.90, 0.94],
                        [0.10, 0.94],
                    ],
                    filled: true,
                },
                Polyline { pts: vec![[0.68, 0.06], [0.68, 0.24], [0.90, 0.24]] },
                Line { x1: 0.22, y1: 0.42, x2: 0.76, y2: 0.42 },
                Line { x1: 0.22, y1: 0.58, x2: 0.76, y2: 0.58 },
                Line { x1: 0.22, y1: 0.74, x2: 0.58, y2: 0.74 },
            ],
            Self::SpeechCallout => vec![
                Polygon {
                    pts: vec![
                        [0.06, 0.08],
                        [0.94, 0.08],
                        [0.94, 0.72],
                        [0.42, 0.72],
                        [0.20, 0.94],
                        [0.24, 0.72],
                        [0.06, 0.72],
                    ],
                    filled: true,
                },
            ],
            Self::TerminatorPill => vec![
                Polygon {
                    pts: stadium_polygon(0.04, 0.96, 0.10, 0.90),
                    filled: true,
                },
            ],
            Self::Subprocess => vec![
                Rect { x: 0.04, y: 0.08, w: 0.92, h: 0.84, rounded: false, filled: true },
                Line { x1: 0.16, y1: 0.08, x2: 0.16, y2: 0.92 },
                Line { x1: 0.84, y1: 0.08, x2: 0.84, y2: 0.92 },
            ],
            Self::SectionFrame => vec![
                Rect { x: 0.02, y: 0.02, w: 0.96, h: 0.96, rounded: true, filled: true },
                Rect { x: 0.02, y: 0.02, w: 0.36, h: 0.15, rounded: false, filled: false },
            ],
        }
    }

    pub fn label_anchor_pos(self, rect: Rect) -> Pos2 {
        let ratio = self.meta().label_y_ratio;
        Pos2::new(rect.center().x, rect.min.y + rect.height() * ratio)
    }
}

fn cylinder_body_poly(x0: f32, x1: f32, y_top: f32, y_bot: f32, ry: f32) -> Vec<[f32; 2]> {
    let cx = (x0 + x1) * 0.5;
    let rx = (x1 - x0) * 0.5;
    let mut pts = Vec::new();
    // Top-left to bottom-left
    pts.push([x0, y_top]);
    pts.push([x0, y_bot]);
    // Bottom arc (left to right: 180 deg down to 0 deg in screen y-down = 180 -> 0 with +sin)
    let steps = 12;
    for i in 1..steps {
        let t = std::f32::consts::PI * (1.0 - (i as f32) / (steps as f32));
        pts.push([cx + rx * t.cos(), y_bot + ry * t.sin()]);
    }
    pts.push([x1, y_bot]);
    pts.push([x1, y_top]);
    pts
}

fn cloud_polygon() -> Vec<[f32; 2]> {
    // Smooth puffy cloud silhouette
    vec![
        [0.24, 0.84],
        [0.12, 0.80],
        [0.06, 0.68],
        [0.08, 0.54],
        [0.18, 0.44],
        [0.22, 0.28],
        [0.34, 0.16],
        [0.50, 0.14],
        [0.64, 0.20],
        [0.74, 0.32],
        [0.86, 0.36],
        [0.94, 0.50],
        [0.92, 0.68],
        [0.84, 0.80],
        [0.74, 0.84],
    ]
}

fn stadium_polygon(x0: f32, x1: f32, y0: f32, y1: f32) -> Vec<[f32; 2]> {
    let cy = (y0 + y1) * 0.5;
    let r = (y1 - y0) * 0.5;
    let rx = r.min((x1 - x0) * 0.35);
    let mut pts = Vec::new();
    let steps = 8;
    // Right semicircle (-90 to +90 deg)
    for i in 0..=steps {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32) / (steps as f32);
        pts.push([(x1 - rx) + rx * a.cos(), cy + r * a.sin()]);
    }
    // Left semicircle (+90 to +270 deg)
    for i in 0..=steps {
        let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32) / (steps as f32);
        pts.push([(x0 + rx) + rx * a.cos(), cy + r * a.sin()]);
    }
    pts
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomLibraryItem {
    pub id: String,
    pub name: String,
    /// Stored with origin shifted so their combined bounding box starts at (0, 0).
    pub elements: Vec<Element>,
}
