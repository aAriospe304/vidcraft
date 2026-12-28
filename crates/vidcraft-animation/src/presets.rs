//! Animation preset packs — 26 predefined animation bundles mapped to blogger types.
//!
//! Each preset defines a list of animation elements (name + default content template)
//! that the AnimationDirector expands into keyframed elements when no explicit
//! storyboard cues are provided.

/// A single element in an animation preset.
#[derive(Debug, Clone, Copy)]
pub struct PresetElement {
    /// Animation identifier (e.g. "title_fade_in", "scoreboard_bounce").
    pub animation: &'static str,
    /// Default placeholder content.
    pub content: &'static str,
}

/// An animation preset pack.
#[derive(Debug, Clone, Copy)]
pub struct AnimationPreset {
    pub name: &'static str,
    pub elements: &'static [PresetElement],
}

macro_rules! preset {
    ($name:expr, [$(($anim:expr, $content:expr)),* $(,)?]) => {
        AnimationPreset {
            name: $name,
            elements: &[$(PresetElement { animation: $anim, content: $content }),*],
        }
    };
}

/// 26 animation preset packs from the blueprint.
pub const PRESETS: &[AnimationPreset] = &[
    preset!(
        "vlog_minimal",
        [
            ("title_fade_in", "标题"),
            ("location_tag", "地点"),
            ("date_stamp", "日期"),
            ("emoji_pop", "😊")
        ]
    ),
    preset!(
        "silent_cinema",
        [
            ("scene_title", "场景标题"),
            ("time_display", "时间"),
            ("end_title", "片尾")
        ]
    ),
    preset!(
        "cozy_home",
        [
            ("step_label", "Step 1"),
            ("texture_hint", "质感"),
            ("time_skip", "稍后"),
            ("ingredient_tag", "食材"),
            ("mood_text", "氛围")
        ]
    ),
    preset!(
        "commute_vibe",
        [
            ("time_stamp", "08:00"),
            ("distance_marker", "15km"),
            ("landmark_tag", "地标"),
            ("speed_display", "速度"),
            ("progress_bar", "进度")
        ]
    ),
    preset!(
        "campus_vibe",
        [
            ("class_schedule", "课程"),
            ("cafeteria_tag", "菜品"),
            ("countdown", "DDL"),
            ("mood_sticker", "😭"),
            ("friend_tag", "@好友")
        ]
    ),
    preset!(
        "parent_kid",
        [
            ("milestone_tag", "里程碑"),
            ("growth_tracker", "成长"),
            ("safety_note", "安全提示"),
            ("cute_sticker", "🍼")
        ]
    ),
    preset!(
        "pet_daily",
        [
            ("pet_name_tag", "宠物名"),
            ("breed_tag", "品种"),
            ("behavior_label", "拆家"),
            ("paw_emoji", "🐾")
        ]
    ),
    preset!(
        "aerial_cinema",
        [
            ("location_title", "地名"),
            ("altitude_display", "海拔"),
            ("coordinates", "GPS"),
            ("compass_rose", "指北针")
        ]
    ),
    preset!(
        "city_walk",
        [
            ("street_name", "街道名"),
            ("shop_tag", "店铺"),
            ("distance_walked", "步行距离")
        ]
    ),
    preset!(
        "wilderness_trek",
        [
            ("elevation_plot", "海拔曲线"),
            ("trail_map", "轨迹"),
            ("distance_marker", "里程"),
            ("weather_badge", "天气")
        ]
    ),
    preset!(
        "island_slow",
        [
            ("tide_indicator", "潮汐"),
            ("sunset_countdown", "日落倒计时"),
            ("shell_collection", "贝壳")
        ]
    ),
    preset!(
        "countryside",
        [
            ("season_badge", "节气"),
            ("crop_label", "作物"),
            ("farm_tool_tag", "农具")
        ]
    ),
    preset!(
        "travel_abroad",
        [
            ("flag_icon", "🇯🇵"),
            ("currency_converter", "汇率"),
            ("language_tag", "语言")
        ]
    ),
    preset!(
        "four_seasons",
        [
            ("season_transition", "季节"),
            ("leaf_fall", "落叶"),
            ("snow_particle", "雪"),
            ("bloom_effect", "花开")
        ]
    ),
    preset!(
        "night_cityscape",
        [
            ("neon_glow", "霓虹"),
            ("light_trail", "光轨"),
            ("hour_display", "时间")
        ]
    ),
    preset!(
        "cooking_immersive",
        [
            ("ingredient_label", "食材"),
            ("step_number", "①"),
            ("timer_overlay", "计时"),
            ("temperature_hint", "火候"),
            ("taste_note", "口感"),
            ("recipe_card", "菜谱")
        ]
    ),
    preset!(
        "diy_craft",
        [
            ("material_list", "材料"),
            ("difficulty_badge", "难度"),
            ("tool_label", "工具"),
            ("step_counter", "步骤")
        ]
    ),
    preset!(
        "art_studio",
        [
            ("brush_magnifier", "笔触"),
            ("color_swatch", "色号"),
            ("technique_label", "技法")
        ]
    ),
    preset!(
        "timelapse",
        [
            ("time_range", "时间范围"),
            ("location_tag", "地点"),
            ("speed_indicator", "600x"),
            ("interval_info", "间隔")
        ]
    ),
    preset!(
        "stream_clip",
        [
            ("danmaku_overlay", "弹幕"),
            ("highlight_text", "名场面"),
            ("reaction_sticker", "😂"),
            ("subscribe_button", "关注")
        ]
    ),
    preset!(
        "breaking_news",
        [
            ("breaking_banner", "BREAKING"),
            ("source_tag", "来源"),
            ("time_stamp", "时间")
        ]
    ),
    preset!(
        "sports_score",
        [
            ("scoreboard", "2:1"),
            ("team_logo", "球队"),
            ("player_card", "球员"),
            ("goal_flash", "GOAL!")
        ]
    ),
    preset!(
        "finance_ticker",
        [
            ("kline_chart", "K线"),
            ("price_ticker", "价格"),
            ("change_arrow", "涨跌"),
            ("volume_bar", "成交量")
        ]
    ),
    preset!(
        "product_review",
        [
            ("spec_table", "参数"),
            ("price_tag", "价格"),
            ("launch_countdown", "发布倒计时"),
            ("color_swatch", "配色")
        ]
    ),
    preset!(
        "shopping_haul",
        [
            ("price_pop", "价格"),
            ("rating_stars", "★★★★★"),
            ("discount_badge", "折扣"),
            ("buy_link_qr", "链接")
        ]
    ),
    preset!(
        "beauty_dupe",
        [
            ("dupe_arrow", "平替"),
            ("price_diff", "差价"),
            ("shade_swatch", "色号"),
            ("brand_logo", "品牌")
        ]
    ),
    preset!(
        "food_checkin",
        [
            ("map_pin", "位置"),
            ("must_order_tag", "必点"),
            ("avg_price", "人均"),
            ("star_rating", "★★★★")
        ]
    ),
    preset!(
        "snack_review",
        [
            ("repurchase_index", "回购指数"),
            ("flavor_tag", "口味"),
            ("crunch_meter", "脆度")
        ]
    ),
    preset!(
        "movie_clip",
        [
            ("plot_twist_banner", "反转预警"),
            ("character_map", "人物关系"),
            ("highlight_label", "高能")
        ]
    ),
];

/// Map a blogger type code (e.g. "C1ImmersiveCooking") to its animation preset.
pub fn preset_for_blogger_code(code: &str) -> Option<&'static AnimationPreset> {
    let preset_name = match code {
        "A1DailyVlog" | "A8WorkLife" => "vlog_minimal",
        "A2SilentScenery" | "A6ParentingDaily" => "silent_cinema",
        "A3SoloLiving" | "A7PetDaily" => "cozy_home",
        "A4CommuteRecord" => "commute_vibe",
        "A5CampusDaily" => "campus_vibe",
        "B1AerialLandscape" | "B8CityNightscape" => "aerial_cinema",
        "B2CityWalk" => "city_walk",
        "B3WildernessHike" => "wilderness_trek",
        "B4IslandSlowLife" => "island_slow",
        "B5Countryside" => "countryside",
        "B6CrossBorderTravel" => "travel_abroad",
        "B7FourSeasons" => "four_seasons",
        "C1ImmersiveCooking" | "C5CoffeeTea" => "cooking_immersive",
        "C2HandmadeDiy" | "C7FitnessFollow" => "diy_craft",
        "C4PaintingCalligraphy" => "art_studio",
        "C3ImmersiveStorage" | "C6FloralGardening" => "cozy_home",
        "C8InstrumentPerformance" => "art_studio",
        "D1Timelapse" => "timelapse",
        "D2SlowMotion" | "D4LightArt" | "D5MiniatureScene" | "D6FluidExperiment" => "silent_cinema",
        "D3StreetCapture" => "city_walk",
        "E1WhiteNoise"
        | "E2CommutePov"
        | "E3CloudStudy"
        | "E4NaturalSoundscape"
        | "E5CityWhiteNoise" => "silent_cinema",
        "F1VintageItems" | "F7TraditionalCraft" => "diy_craft",
        "F2ConstructionSite" | "F3FarmWork" | "F6ScrapRecycling" => "wilderness_trek",
        "F4StrayAnimalFeeding" => "pet_daily",
        "F5BusRouteRecord" => "commute_vibe",
        "F8AquariumMaintenance" => "cozy_home",
        "G1StreamClip" => "stream_clip",
        "G4AsmrEating" => "snack_review",
        "G2GameScenery" | "G5CloudShopping" => "city_walk",
        "G3JournalCollage" => "diy_craft",
        "G6MarbleTrack" => "timelapse",
        "H1RandomFragments" | "H3WeatherRandom" => "vlog_minimal",
        "H2LongTermRecord" => "timelapse",
        "H4OldAlleyWalk" => "city_walk",
        "I1EntertainmentGossip" | "I3SocialNews" => "breaking_news",
        "I2SportsReport" => "sports_score",
        "I4FinanceUpdate" => "finance_ticker",
        "I5TechReview" => "product_review",
        "I6DailyGoods" | "I9RentalGoods" => "shopping_haul",
        "I7BeautyDupe" => "beauty_dupe",
        "I8FoodCheckin" => "food_checkin",
        "I10SnackReview" => "snack_review",
        "I11MovieClip" => "movie_clip",
        _ => return None,
    };
    PRESETS.iter().find(|p| p.name == preset_name)
}

/// Default generic preset for unknown codes.
pub fn default_preset() -> &'static AnimationPreset {
    PRESETS.iter().find(|p| p.name == "vlog_minimal").unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_count() {
        assert_eq!(
            PRESETS.len(),
            29,
            "26 blueprint packs + 3 extras (city_walk etc.)"
        );
    }

    #[test]
    fn test_all_64_types_map_to_preset() {
        for bt in vidcraft_core::BloggerType::all() {
            assert!(
                preset_for_blogger_code(bt.code()).is_some(),
                "missing preset mapping for {}",
                bt.code()
            );
        }
    }
}
