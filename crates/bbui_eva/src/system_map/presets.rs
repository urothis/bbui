use super::*;

/// Episode 13 MAGI decision screen. The host advances the local Balthasar
/// breach through `MapState::set_intrusion` while the three-panel topology and
/// its orange links remain fixed.
pub fn system_map_magi() -> Result<(Arc<MapTopology>, MapState), SystemMapError> {
    let mut casper = MapNode::new("casper", "CASPER");
    casper.code = Some("3".into());
    casper.kind = Some("chamber".into());
    casper.verdict = Some(MapVerdict::Approve);
    let mut balthasar = MapNode::new("balthasar", "BALTHASAR");
    balthasar.code = Some("2".into());
    balthasar.kind = Some("chamber".into());
    balthasar.verdict = Some(MapVerdict::Pending);
    let mut melchior = MapNode::new("melchior", "MELCHIOR");
    melchior.code = Some("1".into());
    melchior.kind = Some("chamber".into());
    melchior.verdict = Some(MapVerdict::Approve);
    let mut magi = MapNode::new("magi", "MAGI");
    magi.kind = Some("core".into());
    let mut links = Vec::new();
    for id in ["casper", "balthasar", "melchior"] {
        let mut link = MapLink::new(id, "magi");
        link.weight = 3;
        links.push(link);
    }
    let topology = Arc::new(MapTopology::new(
        // The Triad layout places its first peripheral at right and third at
        // left. The episode frame has Melchior right and Casper left.
        vec![melchior, balthasar, casper, magi],
        links,
        vec![],
        Some("magi"),
        MapPlate {
            code: Some("263".into()),
            lines: vec![
                "FILE : MAGI_SYS".into(),
                "EXTENTION : 2004".into(),
                "EX_MODE : OFF".into(),
                "PRIORITY : AAA".into(),
            ],
            title: Some("決議".into()),
            result: Some(("審議中".into(), MapStatus::Warn)),
        },
    )?);
    let mut state = MapState::new(&topology);
    state.set_node_fill(&topology, "casper", Some(Rgba(0.63, 0.78, 0.95, 1.0)))?;
    state.set_node_fill(&topology, "balthasar", Some(Rgba(0.63, 0.78, 0.95, 1.0)))?;
    state.set_node_fill(&topology, "melchior", Some(Rgba(0.82, 0.13, 0.10, 1.0)))?;
    state.set_intrusion(&topology, "balthasar", 0.7)?;
    Ok((topology, state))
}

pub fn system_map_triad(
    alert: MapAlert,
    failed: &[&str],
) -> Result<(Arc<MapTopology>, MapState), SystemMapError> {
    let loads = match alert {
        MapAlert::Standby => [22, 18, 26],
        MapAlert::Contact => [48, 41, 57],
        MapAlert::Critical => [71, 88, 79],
        MapAlert::Berserk => [94, 97, 0],
    };
    let names = [
        ("thalamus", "THALAMUS", "SENSORY RELAY"),
        ("cortex", "CORTEX", "REASONING"),
        ("medulla", "MEDULLA", "AUTONOMIC"),
    ];
    let mut nodes = names
        .into_iter()
        .enumerate()
        .map(|(i, (id, label, role))| {
            let mut node = MapNode::new(id, label);
            node.code = Some((i + 1).to_string());
            node.kind = Some("chamber".into());
            node.verdict = Some(MapVerdict::Approve);
            node.value = Some(format!("LOAD {}%", loads[i]));
            node.meta = vec![
                format!("ROLE : {role}"),
                format!("CYCLE : {} MS", ["4.1", "3.8", "4.4"][i]),
            ];
            node
        })
        .collect::<Vec<_>>();
    if alert == MapAlert::Critical {
        nodes[1].status = MapStatus::Warn;
    }
    if alert == MapAlert::Berserk {
        nodes[2].status = MapStatus::Fail;
        nodes[2].verdict = Some(MapVerdict::Reject);
        nodes[2].value = Some("NO CARRIER".into());
    }
    for id in failed {
        let Some(node) = nodes.iter_mut().find(|node| node.id == *id) else {
            return Err(SystemMapError::MissingNode);
        };
        node.status = MapStatus::Fail;
        node.verdict = Some(MapVerdict::Reject);
        node.value = Some("NO CARRIER".into());
    }
    let approvals = nodes
        .iter()
        .filter(|node| node.verdict == Some(MapVerdict::Approve))
        .count();
    let mut core = MapNode::new("triad", "TRIAD");
    core.kind = Some("core".into());
    core.meta = vec!["ARBITER : 2 OF 3".into(), "UNIT : KESTREL-04".into()];
    let links = nodes
        .iter()
        .map(|node| {
            let mut link = MapLink::new(&node.id, "triad");
            link.weight = 3;
            link
        })
        .collect();
    nodes.push(core);
    let plate = MapPlate {
        code: Some("204".into()),
        lines: vec![
            "FILE : TRIAD_SYS".into(),
            "EXTENSION : 4004".into(),
            format!(
                "EX_MODE : {}",
                if alert == MapAlert::Berserk {
                    "ON"
                } else {
                    "OFF"
                }
            ),
            "PRIORITY : AAA".into(),
        ],
        title: Some("決議".into()),
        result: Some((
            if approvals == 3 {
                "可決 3/3".into()
            } else {
                format!("否決 {}/3", 3 - approvals)
            },
            if approvals == 3 {
                MapStatus::Ok
            } else {
                MapStatus::Fail
            },
        )),
    };
    let topology = Arc::new(MapTopology::new(
        nodes,
        links,
        vec![],
        Some("triad"),
        plate,
    )?);
    let state = MapState::new(&topology);
    Ok((topology, state))
}

pub fn system_map_kubernetes(
    failed: &[&str],
) -> Result<(Arc<MapTopology>, MapState), SystemMapError> {
    let pods: [&[(&str, &str, MapStatus, &str)]; 4] = [
        &[
            ("api", "7F9C", MapStatus::Ok, "CPU 41%"),
            ("api", "2B1D", MapStatus::Ok, "CPU 38%"),
            ("web", "C4E0", MapStatus::Ok, "CPU 12%"),
            ("auth", "91AA", MapStatus::Ok, "CPU 9%"),
            ("dns", "0D3E", MapStatus::Ok, "CPU 3%"),
        ],
        &[
            ("api", "5E72", MapStatus::Ok, "CPU 44%"),
            ("worker", "A13F", MapStatus::Warn, "RESTART 6"),
            ("worker", "D920", MapStatus::Ok, "CPU 61%"),
            ("queue", "88B1", MapStatus::Ok, "LAG 40MS"),
        ],
        &[
            ("pg", "0", MapStatus::Ok, "PRIMARY"),
            ("cache", "4C2A", MapStatus::Ok, "HIT 97%"),
            ("web", "1F7B", MapStatus::Ok, "CPU 15%"),
            ("ingest", "E05C", MapStatus::Ok, "120/S"),
        ],
        &[
            ("pg", "1", MapStatus::Ok, "REPLICA"),
            ("cache", "B7D3", MapStatus::Ok, "HIT 95%"),
            ("metrics", "3A90", MapStatus::Ok, "CPU 22%"),
            ("batch", "6612", MapStatus::Idle, "PENDING"),
        ],
    ];
    let mut core = MapNode::new("cp", "CONTROL PLANE");
    core.kind = Some("control-plane".into());
    core.meta = vec![
        "API : 1.31".into(),
        "ETCD : 3 MEMBERS".into(),
        "REGION : K4-WEST".into(),
    ];
    let mut nodes = vec![core];
    let mut links = Vec::new();
    let mut groups = Vec::new();
    for (wi, items) in pods.into_iter().enumerate() {
        let worker = format!("node-{}", (b'a' + wi as u8) as char);
        let mut node = MapNode::new(&worker, worker.to_uppercase());
        node.kind = Some("node".into());
        node.group = Some(worker.clone());
        node.hub = true;
        node.value = Some(format!("{} PODS", items.len()));
        node.meta = vec![
            format!("ZONE : K4-{}", (b'A' + wi as u8) as char),
            "KUBELET : 1.31".into(),
            "CPU : 8 CORES".into(),
        ];
        nodes.push(node);
        let mut back = MapLink::new("cp", &worker);
        back.weight = 3;
        links.push(back);
        for (app, code, status, value) in items {
            let id = format!("{worker}/{app}-{code}");
            let mut pod = MapNode::new(&id, app.to_uppercase());
            pod.code = Some((*code).into());
            pod.kind = Some("pod".into());
            pod.group = Some(worker.clone());
            pod.status = *status;
            pod.value = Some((*value).into());
            pod.meta = vec![
                format!(
                    "NAMESPACE : {}",
                    if *app == "dns" { "KUBE-SYSTEM" } else { "PROD" }
                ),
                format!("NODE : {}", worker.to_uppercase()),
            ];
            nodes.push(pod);
            links.push(MapLink::new(&worker, &id));
        }
        let mut group = MapGroup::new(&worker, worker.to_uppercase());
        group.code = Some(format!("ZONE {}", (b'A' + wi as u8) as char));
        groups.push(group);
    }
    let mut repl = MapLink::new("node-c/pg-0", "node-d/pg-1");
    repl.label = Some("REPL".into());
    links.push(repl);
    let plate = MapPlate {
        code: Some("K8S-31".into()),
        lines: vec![
            "CLUSTER : KESTREL-PROD".into(),
            "NODES : 4 · PODS : 17".into(),
            "SCHED : SPREAD".into(),
        ],
        title: Some("系統図".into()),
        result: None,
    };
    let topology = Arc::new(MapTopology::new(nodes, links, groups, Some("cp"), plate)?);
    let mut state = MapState::new(&topology);
    state.fail(&topology, failed)?;
    Ok((topology, state))
}

const REGIONS: [&str; 8] = [
    "NORTH", "EAST", "SOUTH", "WEST", "HARBOR", "RIDGE", "MESA", "TUNDRA",
];
const VALUES: [&str; 9] = [
    "92 KM/H", "88 KM/H", "PARKED", "71 KM/H", "64 KM/H", "58 KM/H", "80 KM/H", "44 KM/H",
    "77 KM/H",
];
pub fn system_map_fleet(
    failed: &[&str],
    size: Option<(usize, usize)>,
) -> Result<(Arc<MapTopology>, MapState), SystemMapError> {
    let (region_count, total) = size.map_or((4, 20), |(regions, units)| {
        (regions.clamp(2, 8), units.clamp(regions.clamp(2, 8), 200))
    });
    let mut hub = MapNode::new("hub", "GROUND HUB");
    hub.kind = Some("hub".into());
    hub.meta = vec!["SITE : K4 DEPOT".into(), "UPLINK : 2 × 10 GBIT".into()];
    let mut nodes = vec![hub];
    let mut links = Vec::new();
    let mut groups = Vec::new();
    for (ri, name) in REGIONS.iter().take(region_count).enumerate() {
        let rid = name.to_lowercase();
        let relay = format!("relay-{rid}");
        let count = if size.is_none() {
            [5, 6, 4, 5][ri]
        } else {
            total / region_count + usize::from(ri < total % region_count)
        };
        let mut node = MapNode::new(&relay, format!("RELAY {}", &name[..1]));
        node.code = Some((ri + 1).to_string());
        node.kind = Some("relay".into());
        node.group = Some(rid.clone());
        node.hub = true;
        node.value = Some(format!("{count} UNITS"));
        node.meta = vec![format!("REGION : {name}"), "BACKHAUL : FIBRE".into()];
        nodes.push(node);
        let mut link = MapLink::new("hub", &relay);
        link.weight = 3;
        if ri == 1 {
            link.label = Some("38 MS".into());
        }
        links.push(link);
        for j in 0..count {
            let id = format!("K4-{}{:02}", ri + 1, j + 1);
            let value = if size.is_none() {
                match (ri, j) {
                    (0, 2) => "LOW FUEL",
                    (1, 2) => "NO SIGNAL",
                    (3, 1) => "70 KM/H",
                    _ => VALUES[(ri * 5 + j * 3) % VALUES.len()],
                }
            } else {
                VALUES[(ri * 5 + j * 3) % VALUES.len()]
            };
            let mut vehicle = MapNode::new(&id, &id);
            vehicle.kind = Some("vehicle".into());
            vehicle.group = Some(rid.clone());
            vehicle.value = Some(value.into());
            vehicle.meta = vec![format!("REGION : {name}"), "LINK : LTE".into()];
            if size.is_none() && (ri, j) == (0, 2) {
                vehicle.status = MapStatus::Warn;
            }
            if size.is_none() && (ri, j) == (1, 2) {
                vehicle.status = MapStatus::Offline;
                vehicle.meta[1] = "LINK : LOST".into();
            }
            if size.is_none() && (ri, j) == (2, 3) {
                vehicle.status = MapStatus::Idle;
            }
            nodes.push(vehicle);
            let mut edge = MapLink::new(&relay, &id);
            if size.is_none() && (ri, j) == (1, 2) {
                edge.status = MapStatus::Offline;
            }
            if size.is_none() && (ri, j) == (3, 1) {
                edge.status = MapStatus::Warn;
            }
            links.push(edge);
        }
        let mut group = MapGroup::new(&rid, *name);
        group.code = Some(format!("R{}", ri + 1));
        groups.push(group);
    }
    let plate = MapPlate {
        code: Some(format!("FLT-{total}")),
        lines: vec![
            "FLEET : KESTREL GROUND".into(),
            format!("UNITS : {total} · RELAYS : {region_count}"),
            "POLL : 1 S".into(),
        ],
        title: Some("通信網".into()),
        result: None,
    };
    let topology = Arc::new(MapTopology::new(nodes, links, groups, Some("hub"), plate)?);
    let mut state = MapState::new(&topology);
    state.fail(&topology, failed)?;
    Ok((topology, state))
}
