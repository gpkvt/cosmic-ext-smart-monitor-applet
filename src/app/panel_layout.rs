use crate::fritz::FritzSettings;

/// Group related panel items when the two-line layout is enabled.
pub(super) fn panel_order_group_key(id: &str, multiline: bool, split_temperature: bool) -> &str {
    if multiline {
        match id {
            "weather" | "temperature" if !split_temperature => "weather-temperature",
            "power-consumption" | "solar-power" => "power-solar",
            _ => id,
        }
    } else {
        id
    }
}

pub(super) fn panel_order_groups(order: &[String], multiline: bool, split_temperature: bool) -> Vec<Vec<String>> {
    let mut groups: Vec<Vec<String>> = Vec::new();
    for item in order {
        let key = panel_order_group_key(item, multiline, split_temperature);
        if let Some(group) = groups
            .iter_mut()
            .find(|group| panel_order_group_key(&group[0], multiline, split_temperature) == key)
        {
            group.push(item.clone());
        } else {
            groups.push(vec![item.clone()]);
        }
    }
    groups
}

pub(super) fn panel_order_group_leader(order: &[String], item: &str, multiline: bool, split_temperature: bool) -> bool {
    if !multiline {
        return true;
    }
    panel_order_groups(order, true, split_temperature)
        .iter()
        .any(|group| group.first().is_some_and(|first| first == item))
}

pub(super) fn panel_order_move_available(
    order: &[String],
    item: &str,
    move_up: bool,
    multiline: bool,
    split_temperature: bool,
) -> bool {
    if !multiline {
        let Some(index) = order.iter().position(|existing| existing == item) else {
            return false;
        };
        return if move_up {
            index > 0
        } else {
            index + 1 < order.len()
        };
    }

    let groups = panel_order_groups(order, true, split_temperature);
    let Some(index) = groups
        .iter()
        .position(|group| group.iter().any(|member| member == item))
    else {
        return false;
    };
    if move_up {
        index > 0
    } else {
        index + 1 < groups.len()
    }
}

pub(super) fn move_panel_order(order: &mut Vec<String>, item: &str, move_up: bool, multiline: bool, split_temperature: bool) -> bool {
    if !multiline {
        let Some(index) = order.iter().position(|existing| existing == item) else {
            return false;
        };
        let target = if move_up {
            index.checked_sub(1)
        } else if index + 1 < order.len() {
            Some(index + 1)
        } else {
            None
        };
        if let Some(target) = target {
            order.swap(index, target);
            return true;
        }
        return false;
    }

    let mut groups = panel_order_groups(order, true, split_temperature);
    let Some(index) = groups
        .iter()
        .position(|group| group.iter().any(|member| member == item))
    else {
        return false;
    };
    let target = if move_up {
        index.checked_sub(1)
    } else if index + 1 < groups.len() {
        Some(index + 1)
    } else {
        None
    };
    let Some(target) = target else {
        return false;
    };

    groups.swap(index, target);
    *order = groups.into_iter().flatten().collect();
    true
}

pub(super) fn panel_item_label(id: &str) -> &'static str {
    match id {
        "weather" => "Outdoor",
        "power-consumption" => "Power consumption",
        "solar-power" => "Solar power",
        "internet-bandwidth" => "Internet bandwidth",
        "temperature" => "Temperature",
        "humidity" => "Humidity",
        _ => "Unknown item",
    }
}


/// Shared persisted visibility state for Panel settings and item-order controls.
pub(super) fn panel_item_is_visible(hidden_items: &[String], id: &str) -> bool {
    !hidden_items.iter().any(|hidden| hidden == id)
}

pub(super) fn set_panel_item_visibility(hidden_items: &mut Vec<String>, id: &str, visible: bool) {
    hidden_items.retain(|hidden| hidden != id);
    if !visible {
        hidden_items.push(id.to_string());
    }
}

/// Effective panel availability, including options that constrain an item.
pub(super) fn panel_item_is_enabled(settings: &FritzSettings, id: &str) -> bool {
    (match id {
        "internet-bandwidth" => settings.panel_internet_bandwidth,
        _ => true,
    }) && panel_item_is_visible(&settings.hidden_panel_items, id)
}
