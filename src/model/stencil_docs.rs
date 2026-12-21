use crate::model::stencil::StencilKind;

#[derive(Debug, Clone, Copy)]
pub struct StencilGuide {
    pub explanation: &'static str,
    pub examples: &'static [&'static str],
    pub chai_tip: &'static str,
}

pub fn stencil_guide(kind: StencilKind) -> StencilGuide {
    match kind {
        // ── Data & Storage ──────────────────────────────────────────────────
        StencilKind::Database => StencilGuide {
            explanation: "Haanji! Yeh aapke system ka main godown hai jahan users, orders aur saara structured data permanently save hota hai. Server restart ho jaye tab bhi data safe rahe, iske liye sidha database lagate hain.",
            examples: &["PostgreSQL", "MySQL", "MongoDB"],
            chai_tip: "Indexing bhoolna mat, warna production mein slow queries rula dengi.",
        },
        StencilKind::ReplicatedDb => StencilGuide {
            explanation: "Ek akela database jab heavy read traffic ya crash handle nahi kar paata, tab Primary-Replica cluster banate hain. Writes primary pe jaate hain aur reads multiple replicas pe — high availability pakki!",
            examples: &["Postgres Streaming", "MySQL Cluster", "Mongo Atlas"],
            chai_tip: "Replication lag dhyan mein rakho — turant write ke baad read pe thoda delay aa sakta hai.",
        },
        StencilKind::Cache => StencilGuide {
            explanation: "Dekho, har chhoti request ke liye database ko pareshan karna achhi baat nahi hai. Frequently accessed data RAM mein rakho taaki response milliseconds mein aaye — chai thandi hone se pehle!",
            examples: &["Redis", "Valkey", "Memcached"],
            chai_tip: "TTL (expiry) zaroor set karo, warna stale data ke ajeeb bugs aayenge.",
        },
        StencilKind::ObjectStorage => StencilGuide {
            explanation: "Images, videos, PDFs aur backups database mein daalna sabse badi galti hoti hai. Unke liye Object Bucket use karo — sasta, almost unlimited storage aur seedha URL se serve ho jaata hai.",
            examples: &["AWS S3", "Cloudflare R2", "GCS"],
            chai_tip: "Database mein sirf file ka URL/key rakho, poori binary file nahi.",
        },
        StencilKind::MessageQueue => StencilGuide {
            explanation: "Har kaam turant karna zaroori nahi hota — jaise welcome email bhejna ya video compress karna. Kaam ko queue mein daalo, user ko fast response do, aur background workers aaram se nipta lenge.",
            examples: &["RabbitMQ", "AWS SQS", "BullMQ"],
            chai_tip: "Dead-Letter Queue (DLQ) zaroor lagao taaki failed jobs silently gayab na hon.",
        },
        StencilKind::EventStream => StencilGuide {
            explanation: "Simple queue mein message padh ke delete ho jaata hai, par Event Stream ek append-only log hai. Multiple services ek hi real-time event stream ko apni speed se replay aur consume kar sakti hain.",
            examples: &["Apache Kafka", "Redpanda", "AWS Kinesis"],
            chai_tip: "Tabhi lagao jab sach mein high-throughput event streaming chahiye — warna simple queue kaafi hai.",
        },
        StencilKind::DataWarehouse => StencilGuide {
            explanation: "Live production database pe heavy analytics aur BI reports chalaoge toh app hang ho jayega. Saara historical data warehouse mein sync karo jahan dashboards aur SQL queries makkhan ki tarah chalti hain.",
            examples: &["Snowflake", "BigQuery", "ClickHouse"],
            chai_tip: "OLTP (live app DB) aur OLAP (analytics warehouse) ko hamesha alag rakho.",
        },

        // ── Compute & Systems ───────────────────────────────────────────────
        StencilKind::Server => StencilGuide {
            explanation: "Yeh aapki main compute machine hai jahan aapka backend code, APIs aur business logic run hota hai. Chahe bare-metal ho ya cloud VM, heavy lifting yahin hoti hai.",
            examples: &["AWS EC2", "Linux VPS", "DigitalOcean"],
            chai_tip: "Servers ko stateless rakho taaki zaroorat padne pe 1 se 10 servers turant scale kar sako.",
        },
        StencilKind::Microservice => StencilGuide {
            explanation: "Bade monolith ko chhote independent pieces mein tod do — Auth service, Payments service, Notifications service. Har service apna kaam karti hai aur independently deploy ho sakti hai.",
            examples: &["Docker", "Kubernetes Pod", "Go / Rust / Node"],
            chai_tip: "Day 1 pe microservices mat banao — clean monolith se start karo aur zaroorat pe split karo.",
        },
        StencilKind::LoadBalancer => StencilGuide {
            explanation: "Jab traffic achanak viral ho jaye, toh ek akela server haath khade kar deta hai. Load Balancer traffic police ki tarah incoming requests ko multiple backend servers mein barabar baant deta hai.",
            examples: &["Nginx", "AWS ALB", "HAProxy"],
            chai_tip: "Health checks on rakho taaki kisi dead server pe ek bhi user request na jaye.",
        },
        StencilKind::ApiGateway => StencilGuide {
            explanation: "Yeh aapke backend ka main reception desk hai. Authentication, rate-limiting, logging aur request routing sab yahin handle hota hai, taaki har microservice ko same code baar-baar na likhna pade.",
            examples: &["Kong", "AWS API Gateway", "Envoy"],
            chai_tip: "Rate limiting yahin lagao — DDoS aur runaway client loops dono se bacha lega.",
        },
        StencilKind::WorkerFunction => StencilGuide {
            explanation: "Chhote event-driven kaam jaise image thumbnail banana, webhook handle karna ya cron job chalana — inke liye 24x7 server chalane ki zaroorat nahi. Function likho, trigger ho toh chalega, kaam khatam toh bill zero!",
            examples: &["AWS Lambda", "Cloudflare Workers", "Vercel Fn"],
            chai_tip: "Cold starts ka dhyan rakho agar ultra-low latency APIs bana rahe ho.",
        },
        StencilKind::Firewall => StencilGuide {
            explanation: "Internet pe bots aur attackers har minute aapke endpoints check karte rehte hain. Firewall / WAF security guard ban ke SQL injection, XSS aur suspicious IPs ko gate ke bahar hi rok deta hai.",
            examples: &["Cloudflare WAF", "AWS WAF", "iptables"],
            chai_tip: "Default-deny rule rakho — sirf wahi ports kholo jo sach mein chahiye.",
        },
        StencilKind::BrowserWindow => StencilGuide {
            explanation: "Yeh aapka frontend web client hai jo user ke Chrome, Firefox ya Safari mein chalta hai. HTML, CSS, JS aur React/Next.js yahin render hote hain aur APIs ko call karte hain.",
            examples: &["React", "Next.js", "Chrome / Firefox"],
            chai_tip: "Frontend pe kabhi secrets ya trust-sensitive checks mat rakho — sab kuch inspect ho sakta hai.",
        },
        StencilKind::MobileApp => StencilGuide {
            explanation: "User ki jeb mein chalne wala iOS ya Android client. Web se alag yahan flaky network, offline caching aur push notifications ka extra dhyan rakhna padta hai.",
            examples: &["React Native", "Flutter", "Swift / Kotlin"],
            chai_tip: "API versioning (v1/v2) zaroor rakho kyunki har user turant app update nahi karta.",
        },
        StencilKind::TerminalCli => StencilGuide {
            explanation: "Developers aur DevOps engineers ka asli pyaar! Deployments, migrations, scripts aur automation tools direct command line se bina UI overhead ke tez chalte hain.",
            examples: &["Bash / PowerShell", "Rust CLI", "CI Runner"],
            chai_tip: "Exit codes aur clear help flags do — automation scripts usi pe bharosa karti hain.",
        },

        // ── Cloud & Network ─────────────────────────────────────────────────
        StencilKind::Cloud => StencilGuide {
            explanation: "Simple bhasha mein samjho: Cloud matlab kisi aur ka super-reliable data center jahan aap click karte hi servers, storage aur managed services rent kar lete ho.",
            examples: &["AWS", "Google Cloud", "Azure"],
            chai_tip: "Billing alerts Day 1 pe set karo, warna ek bhoola hua GPU instance shock de dega.",
        },
        StencilKind::InternetGlobe => StencilGuide {
            explanation: "Public internet aur DNS layer jahan se user ka domain name (jaise chai.dev) IP address mein resolve hoke aapke infrastructure tak pahunchta hai.",
            examples: &["DNS", "Route53", "HTTPS / TLS"],
            chai_tip: "HTTPS har jagah mandatory rakho — Let's Encrypt free hai, koi bahana nahi!",
        },
        StencilKind::Cdn => StencilGuide {
            explanation: "Agar aapka server US mein hai aur user Jaipur mein chai peete hue site khol raha hai, toh CDN static assets (images, JS, videos) ko user ke sabse paas wale edge server se serve kar deta hai.",
            examples: &["Cloudflare", "CloudFront", "Fastly"],
            chai_tip: "Cache-Control headers sahi set karo warna naya deploy bhi purana bundle dikhayega.",
        },
        StencilKind::RouterSwitch => StencilGuide {
            explanation: "Network ke andar packets ko sahi raste pe bhejne wala traffic controller. Internal subnets, gateways aur on-prem networks ko connect karne ke liye diagram mein use hota hai.",
            examples: &["NAT Gateway", "Transit Gateway", "L3 Switch"],
            chai_tip: "Private instances ko internet access dene ke liye NAT Gateway lagao, public IP mat do.",
        },
        StencilKind::VpcFrame => StencilGuide {
            explanation: "Cloud mein apna private mohalla banana hai? VPC aapke servers aur databases ko isolated virtual network mein rakhta hai jahan sirf wahi andar aa sakta hai jisko permission ho.",
            examples: &["AWS VPC", "Private Subnet", "Azure VNet"],
            chai_tip: "Databases hamesha private subnet mein rakho — public internet pe kabhi expose mat karo!",
        },

        // ── Users & Actors ──────────────────────────────────────────────────
        StencilKind::UserPerson => StencilGuide {
            explanation: "Har architecture diagram ki shuruat yahin se hoti hai — asli end-user! Chahe customer ho ya viewer, poora system inhi ke experience ko fast aur smooth banane ke liye bana hai.",
            examples: &["Customer", "End User", "Admin"],
            chai_tip: "Diagram explain karte waqt hamesha User se flow start karo — interview mein clarity dikhti hai.",
        },
        StencilKind::TeamGroup => StencilGuide {
            explanation: "Jab multiple users, organization members ya ek poori engineering team simultaneously system ko use kar rahi ho — multi-tenant apps aur collaboration flows dikhane ke liye perfect hai.",
            examples: &["Org / Tenant", "Ops Team", "Subscribers"],
            chai_tip: "Multi-tenant systems mein har query pe tenant_id isolation check zaroor rakho.",
        },
        StencilKind::BotService => StencilGuide {
            explanation: "Aajkal ke systems mein sirf insaan nahi — AI agents, LLM pipelines aur automated bots bhi APIs call karte hain. Tool-calling flows aur background automation dikhane ke liye mast block hai.",
            examples: &["AI Agent", "LLM Worker", "Webhook Bot"],
            chai_tip: "Bots ke liye separate API keys, strict quotas aur guardrails lagana mat bhoolna.",
        },

        // ── Flowchart & Notes ───────────────────────────────────────────────
        StencilKind::StickyNote => StencilGuide {
            explanation: "Whiteboard brainstorming ka sabse kaam ka tool! Quick assumptions, trade-offs, QPS numbers ya 'TODO: add caching later' jaise notes chipkane ke liye use karo.",
            examples: &["Trade-offs", "Capacity Math", "Review Note"],
            chai_tip: "System design mein estimated QPS aur storage math ek sticky note pe side mein likh do.",
        },
        StencilKind::DocumentPage => StencilGuide {
            explanation: "API contracts, JSON payloads, specs, logs ya generated reports ko represent karne ke liye. Jab data kisi structured document ya file ke form mein flow ho raha ho tab yeh lagao.",
            examples: &["OpenAPI Spec", "JSON Payload", "PDF Report"],
            chai_tip: "Schema changes ko backward-compatible rakho taaki purane clients break na hon.",
        },
        StencilKind::SpeechCallout => StencilGuide {
            explanation: "Kisi specific arrow ya component ke paas extra context dena ho — jaise 'JWT verify hota hai yahan' — toh callout bubble se diagram bina clutter ke self-explanatory ban jaata hai.",
            examples: &["Annotation", "Step Note", "Warning"],
            chai_tip: "Short aur crisp rakho — diagram padhne wale ko 5 second mein baat samajh aa jani chahiye.",
        },
        StencilKind::TerminatorPill => StencilGuide {
            explanation: "Flowchart ka clean Start aur End point! User signup flow ho ya CI/CD pipeline, shuruat aur final outcome clearly mark karne se poora flow readable lagta hai.",
            examples: &["Start Flow", "Success", "Abort / Exit"],
            chai_tip: "Happy path ke saath failure / exit state bhi dikhao — real systems mein error paths matter karte hain.",
        },
        StencilKind::Subprocess => StencilGuide {
            explanation: "Jab ek step ke andar apna khud ka chhota workflow chhupa ho — jaise 'Run Payment Pipeline' ya 'Validate & Sanitize'. Main diagram clean rehta hai aur detail alag explain kar sakte ho.",
            examples: &["Auth Flow", "ETL Job", "Checkout Step"],
            chai_tip: "Ek diagram mein 200 boxes mat bharo — complex sub-steps ko Subprocess block mein fold karo.",
        },
        StencilKind::SectionFrame => StencilGuide {
            explanation: "Related components ko ek saaf boundary mein group karne ke liye — jaise 'Frontend Layer', 'Auth Boundary' ya 'Region: ap-south-1'. Isse bada architecture instantly structured dikhta hai.",
            examples: &["Layer Group", "Region", "Bounded Context"],
            chai_tip: "Frame ko Send to Back karke halka background ya dashed border do — super clean lagta hai!",
        },
    }
}
