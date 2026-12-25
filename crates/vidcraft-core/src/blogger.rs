//! 54 video blogger types taxonomy.
//!
//! Each type has a unique code, display name, category, and
//! default animation/export/ai-dependency configuration.

use serde::{Deserialize, Serialize};

/// The 9 major categories of video bloggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlogCategory {
    /// A: Daily life recording (8 types)
    DailyLife,
    /// B: Scenery & travel (8 types)
    SceneryTravel,
    /// C: Vertical life skills (8 types)
    LifeSkills,
    /// D: Creative visuals (6 types)
    CreativeVisual,
    /// E: Zero-expression pure sensory (5 types)
    ZeroExpression,
    /// F: Niche verticals (8 types)
    NicheVertical,
    /// G: Emerging platform derivatives (6 types)
    EmergingPlatform,
    /// H: Completely unthemed random (4 types)
    Unthemed,
    /// I: Template-based mass production (11 types)
    MassProduction,
}

/// All 54 blogger types with unique codes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BloggerType {
    // A: Daily Life (8)
    A1DailyVlog,
    A2SilentScenery,
    A3SoloLiving,
    A4CommuteRecord,
    A5CampusDaily,
    A6ParentingDaily,
    A7PetDaily,
    A8WorkLife,

    // B: Scenery & Travel (8)
    B1AerialLandscape,
    B2CityWalk,
    B3WildernessHike,
    B4IslandSlowLife,
    B5Countryside,
    B6CrossBorderTravel,
    B7FourSeasons,
    B8CityNightscape,

    // C: Life Skills (8)
    C1ImmersiveCooking,
    C2HandmadeDiy,
    C3ImmersiveStorage,
    C4PaintingCalligraphy,
    C5CoffeeTea,
    C6FloralGardening,
    C7FitnessFollow,
    C8InstrumentPerformance,

    // D: Creative Visual (6)
    D1Timelapse,
    D2SlowMotion,
    D3StreetCapture,
    D4LightArt,
    D5MiniatureScene,
    D6FluidExperiment,

    // E: Zero Expression (5)
    E1WhiteNoise,
    E2CommutePov,
    E3CloudStudy,
    E4NaturalSoundscape,
    E5CityWhiteNoise,

    // F: Niche Vertical (8)
    F1VintageItems,
    F2ConstructionSite,
    F3FarmWork,
    F4StrayAnimalFeeding,
    F5BusRouteRecord,
    F6ScrapRecycling,
    F7TraditionalCraft,
    F8AquariumMaintenance,

    // G: Emerging Platform (6)
    G1StreamClip,
    G2GameScenery,
    G3JournalCollage,
    G4AsmrEating,
    G5CloudShopping,
    G6MarbleTrack,

    // H: Unthemed (4)
    H1RandomFragments,
    H2LongTermRecord,
    H3WeatherRandom,
    H4OldAlleyWalk,

    // I: Mass Production (11)
    I1EntertainmentGossip,
    I2SportsReport,
    I3SocialNews,
    I4FinanceUpdate,
    I5TechReview,
    I6DailyGoods,
    I7BeautyDupe,
    I8FoodCheckin,
    I9RentalGoods,
    I10SnackReview,
    I11MovieClip,
}

impl BloggerType {
    /// Human-readable display name in Chinese.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::A1DailyVlog => "纯日常流水vlog",
            Self::A2SilentScenery => "无声风景随拍",
            Self::A3SoloLiving => "独居/合租生活",
            Self::A4CommuteRecord => "通勤/赶路记录",
            Self::A5CampusDaily => "校园日常",
            Self::A6ParentingDaily => "带娃日常",
            Self::A7PetDaily => "宠物日常",
            Self::A8WorkLife => "打工摸鱼日常",
            Self::B1AerialLandscape => "纯航拍风光",
            Self::B2CityWalk => "城市漫步",
            Self::B3WildernessHike => "荒野徒步",
            Self::B4IslandSlowLife => "海岛/海边慢生活",
            Self::B5Countryside => "乡村田园",
            Self::B6CrossBorderTravel => "跨境旅行",
            Self::B7FourSeasons => "四季风物",
            Self::B8CityNightscape => "城市夜景",
            Self::C1ImmersiveCooking => "沉浸式美食制作",
            Self::C2HandmadeDiy => "手作DIY",
            Self::C3ImmersiveStorage => "沉浸式收纳",
            Self::C4PaintingCalligraphy => "绘画/书法",
            Self::C5CoffeeTea => "咖啡/茶饮制作",
            Self::C6FloralGardening => "花艺绿植",
            Self::C7FitnessFollow => "健身跟练",
            Self::C8InstrumentPerformance => "乐器演奏",
            Self::D1Timelapse => "延时摄影",
            Self::D2SlowMotion => "慢动作特写",
            Self::D3StreetCapture => "街头抓拍",
            Self::D4LightArt => "光影艺术",
            Self::D5MiniatureScene => "微缩场景",
            Self::D6FluidExperiment => "流体/实验视觉",
            Self::E1WhiteNoise => "纯白噪音场景",
            Self::E2CommutePov => "第一视角通勤记录",
            Self::E3CloudStudy => "纯云陪伴学习",
            Self::E4NaturalSoundscape => "自然声景",
            Self::E5CityWhiteNoise => "城市白噪音",
            Self::F1VintageItems => "老物件日常把玩",
            Self::F2ConstructionSite => "工地日常记录",
            Self::F3FarmWork => "农田劳作纪实",
            Self::F4StrayAnimalFeeding => "流浪动物投喂",
            Self::F5BusRouteRecord => "公交线路全程记录",
            Self::F6ScrapRecycling => "废品回收纪实",
            Self::F7TraditionalCraft => "传统老手艺纪实",
            Self::F8AquariumMaintenance => "鱼缸/生态缸维护",
            Self::G1StreamClip => "直播切片剪辑",
            Self::G2GameScenery => "游戏风景漫游",
            Self::G3JournalCollage => "手账拼贴过程",
            Self::G4AsmrEating => "声控吃播",
            Self::G5CloudShopping => "云逛超市/市场",
            Self::G6MarbleTrack => "弹珠/轨道玩具",
            Self::H1RandomFragments => "随手拍碎片",
            Self::H2LongTermRecord => "时间跨度长期记录",
            Self::H3WeatherRandom => "天气随机记录",
            Self::H4OldAlleyWalk => "城市老巷扫街",
            Self::I1EntertainmentGossip => "娱乐八卦速报",
            Self::I2SportsReport => "体育赛事战报",
            Self::I3SocialNews => "社会热点快讯",
            Self::I4FinanceUpdate => "财经行情解读",
            Self::I5TechReview => "科技新品速评",
            Self::I6DailyGoods => "日用品种草",
            Self::I7BeautyDupe => "美妆平替安利",
            Self::I8FoodCheckin => "美食探店打卡",
            Self::I9RentalGoods => "租房好物推荐",
            Self::I10SnackReview => "零食测评安利",
            Self::I11MovieClip => "影视解说切片",
        }
    }

    /// The category this type belongs to.
    pub fn category(&self) -> BlogCategory {
        match self {
            Self::A1DailyVlog | Self::A2SilentScenery | Self::A3SoloLiving
            | Self::A4CommuteRecord | Self::A5CampusDaily | Self::A6ParentingDaily
            | Self::A7PetDaily | Self::A8WorkLife => BlogCategory::DailyLife,
            Self::B1AerialLandscape | Self::B2CityWalk | Self::B3WildernessHike
            | Self::B4IslandSlowLife | Self::B5Countryside | Self::B6CrossBorderTravel
            | Self::B7FourSeasons | Self::B8CityNightscape => BlogCategory::SceneryTravel,
            Self::C1ImmersiveCooking | Self::C2HandmadeDiy | Self::C3ImmersiveStorage
            | Self::C4PaintingCalligraphy | Self::C5CoffeeTea | Self::C6FloralGardening
            | Self::C7FitnessFollow | Self::C8InstrumentPerformance => BlogCategory::LifeSkills,
            Self::D1Timelapse | Self::D2SlowMotion | Self::D3StreetCapture
            | Self::D4LightArt | Self::D5MiniatureScene | Self::D6FluidExperiment => BlogCategory::CreativeVisual,
            Self::E1WhiteNoise | Self::E2CommutePov | Self::E3CloudStudy
            | Self::E4NaturalSoundscape | Self::E5CityWhiteNoise => BlogCategory::ZeroExpression,
            Self::F1VintageItems | Self::F2ConstructionSite | Self::F3FarmWork
            | Self::F4StrayAnimalFeeding | Self::F5BusRouteRecord | Self::F6ScrapRecycling
            | Self::F7TraditionalCraft | Self::F8AquariumMaintenance => BlogCategory::NicheVertical,
            Self::G1StreamClip | Self::G2GameScenery | Self::G3JournalCollage
            | Self::G4AsmrEating | Self::G5CloudShopping | Self::G6MarbleTrack => BlogCategory::EmergingPlatform,
            Self::H1RandomFragments | Self::H2LongTermRecord
            | Self::H3WeatherRandom | Self::H4OldAlleyWalk => BlogCategory::Unthemed,
            Self::I1EntertainmentGossip | Self::I2SportsReport | Self::I3SocialNews
            | Self::I4FinanceUpdate | Self::I5TechReview | Self::I6DailyGoods
            | Self::I7BeautyDupe | Self::I8FoodCheckin | Self::I9RentalGoods
            | Self::I10SnackReview | Self::I11MovieClip => BlogCategory::MassProduction,
        }
    }

    /// Whether this type uses template-based content structure.
    pub fn is_template_based(&self) -> bool {
        matches!(self.category(), BlogCategory::MassProduction)
            || matches!(self, Self::G1StreamClip)
    }

    /// Whether this type typically has zero on-screen text/subtitles.
    pub fn is_zero_text(&self) -> bool {
        matches!(self.category(), BlogCategory::ZeroExpression | BlogCategory::Unthemed)
            || matches!(self, Self::A2SilentScenery | Self::D1Timelapse | Self::D2SlowMotion)
    }

    /// Default export aspect ratio.
    pub fn default_aspect_ratio(&self) -> &'static str {
        match self.category() {
            BlogCategory::SceneryTravel | BlogCategory::CreativeVisual | BlogCategory::ZeroExpression => "16:9",
            _ => "9:16",
        }
    }

    /// All 54 types as a slice.
    pub fn all() -> &'static [BloggerType] {
        use BloggerType::*;
        &[
            A1DailyVlog, A2SilentScenery, A3SoloLiving, A4CommuteRecord, A5CampusDaily,
            A6ParentingDaily, A7PetDaily, A8WorkLife,
            B1AerialLandscape, B2CityWalk, B3WildernessHike, B4IslandSlowLife,
            B5Countryside, B6CrossBorderTravel, B7FourSeasons, B8CityNightscape,
            C1ImmersiveCooking, C2HandmadeDiy, C3ImmersiveStorage, C4PaintingCalligraphy,
            C5CoffeeTea, C6FloralGardening, C7FitnessFollow, C8InstrumentPerformance,
            D1Timelapse, D2SlowMotion, D3StreetCapture, D4LightArt, D5MiniatureScene, D6FluidExperiment,
            E1WhiteNoise, E2CommutePov, E3CloudStudy, E4NaturalSoundscape, E5CityWhiteNoise,
            F1VintageItems, F2ConstructionSite, F3FarmWork, F4StrayAnimalFeeding,
            F5BusRouteRecord, F6ScrapRecycling, F7TraditionalCraft, F8AquariumMaintenance,
            G1StreamClip, G2GameScenery, G3JournalCollage, G4AsmrEating,
            G5CloudShopping, G6MarbleTrack,
            H1RandomFragments, H2LongTermRecord, H3WeatherRandom, H4OldAlleyWalk,
            I1EntertainmentGossip, I2SportsReport, I3SocialNews, I4FinanceUpdate,
            I5TechReview, I6DailyGoods, I7BeautyDupe, I8FoodCheckin,
            I9RentalGoods, I10SnackReview, I11MovieClip,
        ]
    }
}

impl std::fmt::Display for BloggerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

impl std::str::FromStr for BloggerType {
    type Err = String;
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        for t in Self::all() {
            if t.display_name() == s {
                return Ok(t.clone());
            }
        }
        Err(format!("Unknown blogger type: {}", s))
    }
}