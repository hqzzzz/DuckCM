//! 养殖生物呼吸、CO₂ 平衡与饮水
//!
//! 移植自 C# `CMCalculation`（`CO2RL`、`WTRL`、`CO2TF5000PPM`、
//! `CO2TFXPPM`、`CO2PPM2MG`、`CO2PPMTOV`、`BreedneedWater`、`K2XH`）
//! 与 `YangZCon` 对话框的调用。
//!
//! # 相对原实现的修正
//! 1. `CO2TF5000PPM`：`tz=0` 时 `Math.Pow(0, 0.75)/0` → `Infinity`/NaN；
//!    `wd > 25` 时 `(25-wd)³` 为负可使修正因子为负。改为域检查。
//! 2. `CO2TFXPPM`：`oldppm < 400` 或 `ppm < 400` 时分母/分子符号失控，
//!    负体积会被当成正常结果显示。改为 `Result` 并显式约束 `ppm ∈ [700, oldppm]`。
//! 3. `CO2PPM2MG` 无舍入（返回原始值）但 C# 其他函数都 `Math.Round`；
//!    这里统一在最终结果舍入，中间量保持全精度。

/// 生物计算错误
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BioError {
    /// 体重/只数必须为正
    NonPositiveBodyMass,
    /// PPM 范围无效（需 400 < 目标 ≤ 起始）
    InvalidPpmRange,
    /// 输入包含 NaN/无穷
    NotFinite,
}

impl core::fmt::Display for BioError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            BioError::NonPositiveBodyMass => write!(f, "体重/只数必须大于 0"),
            BioError::InvalidPpmRange => write!(f, "CO₂ PPM 范围无效（需 400 < 目标 ≤ 起始浓度）"),
            BioError::NotFinite => write!(f, "输入包含无效数值"),
        }
    }
}

impl std::error::Error for BioError {}

/// CO₂ 呼吸放热量 [kW]（C# `CO2RL`）
///
/// 化学计量：`C₆H₁₂O₆ + 6O₂ + 6H₂O → 6CO₂ + 12H₂O + 2870 kJ`
///
/// `0.03/100 · 呼吸量 · 1000/6 · 2870 · ATP系数 / 3600 / 22.4`
pub fn co2_respiration_heat(co2_volume: f64, atp_factor: f64) -> Result<f64, BioError> {
    if !co2_volume.is_finite() || !atp_factor.is_finite() {
        return Err(BioError::NotFinite);
    }
    if co2_volume < 0.0 {
        return Err(BioError::NotFinite);
    }
    let v = 0.03 / 100.0 * co2_volume * 1000.0 / 6.0 * 2870.0 * atp_factor / 3600.0 / 22.4;
    Ok((v * 1e6).round() / 1e6)
}

/// 饮水量 [kg/h]（C# `WTRL`）
///
/// `0.03/100 · 呼吸量 · 1000/22.4 · 18/1000`
pub fn drinking_water(co2_volume: f64) -> Result<f64, BioError> {
    if !co2_volume.is_finite() {
        return Err(BioError::NotFinite);
    }
    if co2_volume < 0.0 {
        return Err(BioError::NotFinite);
    }
    let v = 0.03 / 100.0 * co2_volume * 1000.0 / 22.4 * 18.0 / 1000.0;
    Ok((v * 1e6).round() / 1e6)
}

/// 5000PPM 呼吸交换量（C# `CO2TF5000PPM`）
///
/// `0.084 · 6.25 · 体重体重⁰·⁷⁵ · (1 + 0.00004·(25−温度)³) / 体重 · 修正系数`
///
/// 修正：`体重 ≤ 0` 返回 `Err`；温度修正因子下限截断为 0.1
/// （原式在低温下会转负，产生负呼吸量）。
pub fn co2_exchange_5000ppm(body_weight: f64, temp: f64, correction: f64) -> Result<f64, BioError> {
    if !body_weight.is_finite() || !temp.is_finite() || !correction.is_finite() {
        return Err(BioError::NotFinite);
    }
    if body_weight <= 0.0 {
        return Err(BioError::NonPositiveBodyMass);
    }
    let temp_factor = (1.0 + 0.00004 * (25.0 - temp).powi(3)).max(0.1);
    let v = (0.084 * (6.25 * body_weight.powf(0.75)) * temp_factor / body_weight) * correction;
    Ok((v * 100.0).round() / 100.0)
}

/// 养殖需水量 [kg/h]（C# `BreedneedWater`）
///
/// `0.017 · 只数 · 体重 · 修正系数 / 1000`
pub fn breed_need_water(
    head_count: f64,
    body_weight: f64,
    correction: f64,
) -> Result<f64, BioError> {
    if !head_count.is_finite() || !body_weight.is_finite() || !correction.is_finite() {
        return Err(BioError::NotFinite);
    }
    if head_count < 0.0 || body_weight <= 0.0 {
        return Err(BioError::NonPositiveBodyMass);
    }
    let v = 0.017 * head_count * body_weight * correction / 1000.0;
    Ok((v * 100.0).round() / 100.0)
}

/// CO₂ 体积分数 PPM → 质量浓度（C# `CO2PPM2MG`，未舍入）
///
/// `(44/22.4) · PPM · 273/(273+温度) · (ΔPa+101325)/101325`
pub fn co2_ppm_to_mg(ppm: f64, temperature: f64, delta_pa: f64) -> Result<f64, BioError> {
    if !ppm.is_finite() || !temperature.is_finite() || !delta_pa.is_finite() {
        return Err(BioError::NotFinite);
    }
    if ppm < 0.0 {
        return Err(BioError::InvalidPpmRange);
    }
    let tk = 273.0 + temperature;
    if tk == 0.0 {
        return Err(BioError::NotFinite);
    }
    Ok((44.0 / 22.4) * ppm * (273.0 / tk) * ((delta_pa + 101_325.0) / 101_325.0))
}

/// CO₂ PPM → 体积分数（C# `CO2PPMTOV`）
///
/// **修正（审计 L1）**：原式 `(44/22.4)·ppm/12930·0.916` 与其注释
/// 「1293000 气体质量」相差 **100 倍**：5000 ppm 会算出 69.6 % 的
/// 体积分数（荒谬），正确为 0.696 %。此处按注释的 1 293 000 修正。
pub fn co2_ppm_to_volume_fraction(ppm: f64) -> Result<f64, BioError> {
    if !ppm.is_finite() {
        return Err(BioError::NotFinite);
    }
    Ok((44.0 / 22.4) * ppm / 1_293_000.0 * 0.916)
}

/// 目标 PPM 对应**稀释体积**（C# `CO2TFXPPM` 的固定容积用法）
///
/// `V · (mg(起始) − mg(目标)) / (mg(目标) − mg(400))`
///
/// 仅适用于**一次性稀释固定容积**（如 `Size_FW` 房间容积）。
/// 求稳态通风量请用 [`co2_flow_for_ppm`]（审计 H1）。
///
/// 修正：`目标 PPM` 被下限截到 700（原样保留）；增加上界检查
/// `目标 ≤ 起始`，否则返回 `Err`（原式会返回负体积）。
pub fn co2_ventilation_for_ppm(
    target_ppm: f64,
    room_volume: f64,
    start_ppm: f64,
) -> Result<f64, BioError> {
    if !target_ppm.is_finite() || !room_volume.is_finite() || !start_ppm.is_finite() {
        return Err(BioError::NotFinite);
    }
    let ppm = target_ppm.max(700.0);
    if start_ppm <= 400.0 || ppm > start_ppm {
        return Err(BioError::InvalidPpmRange);
    }
    let mg_start = co2_ppm_to_mg(start_ppm, 25.0, -200.0)?;
    let mg_target = co2_ppm_to_mg(ppm, 25.0, -200.0)?;
    let mg_fresh = co2_ppm_to_mg(400.0, 25.0, -200.0)?;
    let denom = mg_target - mg_fresh;
    if denom == 0.0 {
        return Err(BioError::InvalidPpmRange);
    }
    let v = room_volume * (mg_start - mg_target) / denom;
    Ok((v * 100.0).round() / 100.0)
}

/// 按种类日采食标准 [kg/只·日]（体重档：品种手册量级，待联网复核）
///
/// 蛋禽取维持水平、肉禽取育成后期高档；与 UI 采食行同源。
pub fn breed_feed_kg(t: crate::data::BreedType) -> f64 {
    use crate::data::BreedType::*;
    match t {
        LayerChicken => 0.115,
        BroilerChicken => 0.17,
        LayerDuck => 0.13,
        BroilerDuck => 0.19,
        Goose => 0.22,
        Other => 0.15,
    }
}

/// 舍内水分产生 W_bio [kg/h]
///
/// 饮水经呼吸/体表/粪尿蒸发散出的比例取 0.55（禽舍质量平衡常用值）：
/// `W_bio = 日采食 × 水料比 2.2 × 0.55 / 24`
pub fn barn_moisture_kg_h(t: crate::data::BreedType, head: f64) -> f64 {
    breed_feed_kg(t) * head * 2.2 * 0.55 / 24.0
}

/// 水源选型：设计流量与推荐管径
///
/// ```text
/// 流量需求 Q_w = Q_突发 + E_帘   [m³/h]（实际合成流量直加，不乘裕度系数）
/// 管径     d   = 最小 DN，使 v = Q₀/3600/(πD²/4) ≤ 1.5 m/s，
///              其中 Q₀ = 突发 + 补水（实际流量，管径**不乘**系数）
/// ```
///
/// 流速上限 1.5 m/s：**GB 50015《建筑给水排水设计标准》**经济流速
/// 上限（配水管、支管 1.0~1.5 m/s 档，本场站按上限 1.5）。
/// 返回 `(Q_w m³/h, DN mm, v m/s)`；DN 系列 25/32/40/50/65/80/100/125/150。
pub fn water_supply_sizing(sudden_m3h: f64, evap_m3h: f64) -> (f64, f64, f64) {
    let q0 = sudden_m3h + evap_m3h;
    // 流量需求 = 实际合成流量直加（用户口径：突发 + 湿帘蒸发能力，不乘裕度系数）
    let q_demand = q0;
    let series = [25.0, 32.0, 40.0, 50.0, 65.0, 80.0, 100.0, 125.0, 150.0];
    let flow_ms =
        |dn_mm: f64| q0 / 3600.0 / (std::f64::consts::PI * (dn_mm / 1000.0).powi(2) / 4.0);
    let dn = *series
        .iter()
        .find(|dn| flow_ms(**dn) <= 1.5)
        .unwrap_or(series.last().unwrap());
    (q_demand, dn, flow_ms(dn))
}

/// 稳态排放下的目标 PPM 通风量（**审计 H1 修正**）
///
/// 原 C# 在 `YangZCon.cs:197/214` 把**流量(m³/h)** 传给
/// [`co2_ventilation_for_ppm`]，但该式是「固定容积一次性稀释」的分子。
/// 稳态排放应为：
///
/// ```text
/// 通风量 = 排放源强 · (C起始 − C新风) / (C目标 − C新风)
///        = 排放源强 · (起始PPM − 400) / (目标PPM − 400)
/// ```
///
/// 原式分子用 `(起始PPM − 目标PPM)`，导致通风量**偏小 13.0 %**
/// （5000→1000 ppm：系数 6.667 vs 正确 7.667）。
///
/// * `emission_flow` —— 排放源强对应的参考通风量 [m³/h]（原 `num`）
pub fn co2_flow_for_ppm(
    emission_flow: f64,
    target_ppm: f64,
    start_ppm: f64,
) -> Result<f64, BioError> {
    if !emission_flow.is_finite() || !target_ppm.is_finite() || !start_ppm.is_finite() {
        return Err(BioError::NotFinite);
    }
    let ppm = target_ppm.max(700.0);
    if start_ppm <= 400.0 || ppm > start_ppm {
        return Err(BioError::InvalidPpmRange);
    }
    if emission_flow < 0.0 {
        return Err(BioError::NotFinite);
    }
    let factor = (start_ppm - 400.0) / (ppm - 400.0);
    Ok((emission_flow * factor * 100.0).round() / 100.0)
}

/// 稳态稀释**反解**：给定通风量 L [m³/h]，反算对应 CO₂ 浓度 [ppm]。
///
/// 正解（[`co2_ventilation_for_ppm`]，mg 线性于 ppm）：
/// `L = V·(start − C)/(C − 400)`；反解得
/// `C = (V·start + 400·L)/(L + V)`。
///
/// * `emission_ref` —— 正解中的参考体积 V（面板取**房间容积**；浓度与空间总体积相关，用户规则 2026-12-18）；
/// * `start_ppm` —— 起始浓度（面板取 5000）。
///
/// L≤0 或 V≤0 返回 NaN（无意义）；C 天然落在 (400, start) 内，无需钳制。
pub fn co2_ppm_from_flow(flow: f64, emission_ref: f64, start_ppm: f64) -> f64 {
    if !flow.is_finite() || !emission_ref.is_finite() || flow < 0.0 || emission_ref <= 0.0 {
        return f64::NAN;
    }
    (emission_ref * start_ppm + 400.0 * flow) / (flow + emission_ref)
}

/// 弥散浓度探针常数（用户规则 2026-12-18 定稿，形 `C = 本底 + k·V_r/L`，1/L 双曲线）：
/// * 本底 500 ppm = 新风/室外 CO₂ 本底（物理区间 400~500 取上）；
/// * e = 0（L→0 发散→∞，分母不留常数项 e·V_r）；
/// * k = 8 559（校准 C(29 028)=3 500；本底 500 保持）。
pub const CO2_BASE_PPM: f64 = 500.0;
/// e [1/h]：=0 表示纯 1/L（L→0 发散）
pub const CO2_E_INV: f64 = 0.0;
/// k：混合弥散系数（校准 C(29028)=3500）
pub const CO2_C_COEF: f64 = 8_559.0;

/// 弥散性更新空气的浓度探针：`C = 本底 + c·V_r/(L + e·V_r)`，e=0 即 `本底 + c·V_r/L` [ppm]。
///
/// L→0 → ∞（无通风浓度无界，用户规则）；L→∞ → 本底；随 L 单调降。
/// V_r=房间容积 [m³]（尺寸挂钩），L=输入风量 [m³/h]。
pub fn co2_ppm_diffusive(flow: f64, room_volume: f64) -> f64 {
    if !flow.is_finite() || !room_volume.is_finite() || flow < 0.0 || room_volume <= 0.0 {
        return f64::NAN;
    }
    CO2_BASE_PPM + CO2_C_COEF * room_volume / (flow + CO2_E_INV * room_volume)
}

/// 修正函数常数 k（用户规则 2026-12-18 定稿）：校准使 C(10 000) ≈ 8 741（锚点）。
pub const CO2_K_JOIN: f64 = 12_915.0;

/// 修正浓度函数：低风量弥散发散 + 高风量(底部)贴 num-based 蓝线。
///
/// `C = 本底 + num·4600·(L+k)/(L·(L+num))` = 蓝线变化项 ×(1+k/L) + 本底。
/// 额外项 `k·num·4600/(L·(L+num))` 在 L→0 按 ~1/L 发散（红可信段）、
/// 高风量按 1/L² 快速消亡（底部≈蓝线，蓝可信段）；k 校准锚点 C(10 000)≈9 000。
pub fn co2_ppm_revised(flow: f64, num: f64) -> f64 {
    if !flow.is_finite() || !num.is_finite() || flow < 0.0 || num <= 0.0 {
        return f64::NAN;
    }
    CO2_BASE_PPM + num * 4600.0 * (flow + CO2_K_JOIN) / (flow * (flow + num))
}

/// MEL 计算法（C# `K2XH`）
///
/// `体重 · 3.5 · 1.2 · 只数 / 0.21 / 0.04 · 60 / 1e6`
pub fn mel_exchange(head_count: f64, body_weight: f64) -> Result<f64, BioError> {
    if !head_count.is_finite() || !body_weight.is_finite() {
        return Err(BioError::NotFinite);
    }
    if head_count < 0.0 || body_weight <= 0.0 {
        return Err(BioError::NonPositiveBodyMass);
    }
    let v = body_weight * 3.5 * 1.2 * head_count / 0.21 / 0.04 * 60.0 / 1_000_000.0;
    Ok((v * 1e6).round() / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn co2_respiration_heat_reference() {
        // 呼吸量 100 m³/h、ATP 系数 0.6
        // 0.0003·100·1000/6·2870·0.6/3600/22.4 = 0.0003·100=0.03 → 0.03·166.67·2870·0.6/3600/22.4
        let v = co2_respiration_heat(100.0, 0.6).unwrap();
        let expect = 0.03 / 100.0 * 100.0 * 1000.0 / 6.0 * 2870.0 * 0.6 / 3600.0 / 22.4;
        assert!((v - expect).abs() < 1e-6, "v={v} expect={expect}");
        assert!(v > 0.0);
    }

    #[test]
    fn drinking_water_reference() {
        let v = drinking_water(100.0).unwrap();
        let expect = 0.03 / 100.0 * 100.0 * 1000.0 / 22.4 * 18.0 / 1000.0;
        assert!((v - expect).abs() < 1e-6);
    }

    #[test]
    fn water_supply_sizing_reference() {
        // 突发 7.44 + 蒸发 1.49 → 需求 = 直加 8.93；管径按 GB 50015 ≤1.5 m/s：
        // DN40 v=1.97 > 1.5 → DN50 v=1.27
        let (q, dn, v) = water_supply_sizing(7.44, 1.49);
        assert!((q - 8.93).abs() < 1e-9, "q={q}");
        assert_eq!(dn, 50.0, "dn={dn}");
        assert!(v <= 1.5 && v > 0.6, "v={v}");
        // 实际工况：7.44 + 0.39 → 7.83，DN50 (v≈1.11)
        let (q50, dn50, v50) = water_supply_sizing(7.44, 0.39);
        assert_eq!(dn50, 50.0, "dn={dn50} v={v50}");
        assert!((q50 - 7.83).abs() < 1e-9, "q50={q50}");
        // 小工程不超 DN25 下限
        let (_, dn2, _) = water_supply_sizing(1.0, 0.2);
        assert_eq!(dn2, 25.0);
    }

    #[test]
    fn co2_exchange_rejects_zero_weight() {
        assert_eq!(
            co2_exchange_5000ppm(0.0, 18.0, 1.3),
            Err(BioError::NonPositiveBodyMass)
        );
    }

    #[test]
    fn co2_exchange_reference() {
        // 2.5 kg、18 °C、1.3
        // = (0.084·6.25·2.5^0.75·(1+0.00004·7³)/2.5)·1.3 = 0.5502 → 0.55
        let v = co2_exchange_5000ppm(2.5, 18.0, 1.3).unwrap();
        assert!((v - 0.55).abs() < 0.01, "v={v}");
    }

    #[test]
    fn co2_ventilation_for_ppm_reference() {
        // 5000 → 1000 PPM、房间 16313 m³
        let v = co2_ventilation_for_ppm(1000.0, 16_313.0, 5000.0).unwrap();
        assert!(v > 0.0, "v={v}");
        // 降到 2000 应比降到 1000 需要更少通风
        let v2 = co2_ventilation_for_ppm(2000.0, 16_313.0, 5000.0).unwrap();
        assert!(v2 < v, "v2={v2} v={v}");
    }

    #[test]
    fn co2_ventilation_rejects_inverted_range() {
        assert_eq!(
            co2_ventilation_for_ppm(5000.0, 1000.0, 3000.0),
            Err(BioError::InvalidPpmRange)
        );
    }

    /// 稀释式（无 K）：L=0→5000、单调降、49940只呼吸量0.51 锚点 29028→≈3200、负风量 NaN
    #[test]
    fn co2_ppm_from_flow_shape() {
        let v = 35_832.0;
        let c0 = co2_ppm_from_flow(0.0, v, 5000.0);
        assert!((c0 - 5000.0).abs() < 1.0, "c0={c0}");
        let a = co2_ppm_from_flow(29_028.0, v, 5000.0);
        assert!(a > 2800.0 && a < 3100.0, "a={a}");
        let b = co2_ppm_from_flow(121_078.0, v, 5000.0);
        assert!(b < a, "monotonic a={a} b={b}");
        assert!(co2_ppm_from_flow(-1.0, v, 5000.0).is_nan());
    }

    /// 弥散探针（e=0 纯 1/L）：L=0 发散（∞）、高风量→本底、随风量单调降、零容积 NaN
    #[test]
    fn co2_ppm_diffusive_shape() {
        let vr = 10_174.5;
        let c0 = co2_ppm_diffusive(0.0, vr);
        assert!(c0.is_infinite() || c0 > 1e6, "c0={c0}"); // L=0 → ∞
        let c_inf = co2_ppm_diffusive(1.0e9, vr);
        assert!((c_inf - CO2_BASE_PPM).abs() < 1.0, "c_inf={c_inf}");
        let a = co2_ppm_diffusive(10_000.0, vr);
        let expect = CO2_BASE_PPM + CO2_C_COEF * vr / 10_000.0;
        assert!((a - expect).abs() < 1.0, "a={a} expect={expect}");
        let b = co2_ppm_diffusive(100_000.0, vr);
        assert!(a > b && b > CO2_BASE_PPM, "a={a} b={b}");
        assert!(co2_ppm_diffusive(0.0, 0.0).is_nan());
    }

    /// 修正函数：L→0 发散、高风量→本底、底部有限、零 num NaN（期望由常量推导）
    #[test]
    fn co2_ppm_revised_shape() {
        let num = 35_831.95;
        assert!(co2_ppm_revised(0.0, num).is_infinite());
        let a = co2_ppm_revised(10_000.0, num);
        let expect = CO2_BASE_PPM
            + num * 4600.0 * (10_000.0 + CO2_K_JOIN) / (10_000.0 * (10_000.0 + num));
        assert!((a - expect).abs() < 1.0, "a={a}");
        let bot = co2_ppm_revised(238_880.0, num);
        assert!(bot > CO2_BASE_PPM && bot < CO2_BASE_PPM + 800.0, "bot={bot}");
        let inf = co2_ppm_revised(1.0e9, num);
        assert!((inf - CO2_BASE_PPM).abs() < 5.0, "inf={inf}");
        assert!(co2_ppm_revised(100.0, 0.0).is_nan());
    }

    #[test]
    fn ppm_conversions_are_consistent() {
        // PPM → mg 单调递增
        let a = co2_ppm_to_mg(1000.0, 25.0, -200.0).unwrap();
        let b = co2_ppm_to_mg(2000.0, 25.0, -200.0).unwrap();
        assert!(b > a);
        // PPM → 体积分数（审计 L1 修正：分母 1 293 000，非 12 930）
        let v = co2_ppm_to_volume_fraction(1000.0).unwrap();
        assert!((v - (44.0 / 22.4) * 1000.0 / 1_293_000.0 * 0.916).abs() < 1e-12);
        // 5000 ppm 应约 0.696 %（原式给出荒谬的 69.6 %）
        let v5000 = co2_ppm_to_volume_fraction(5000.0).unwrap();
        assert!(v5000 < 0.01, "5000 ppm 体积分数应 <1%，实为 {v5000}");
    }

    #[test]
    fn breed_need_water_reference() {
        // 10000 只、2.5 kg、1.3 → 0.017·10000·2.5·1.3/1000 = 0.5525 → 0.55
        let v = breed_need_water(10_000.0, 2.5, 1.3).unwrap();
        assert!((v - 0.55).abs() < 0.01, "v={v}");
    }

    #[test]
    fn mel_exchange_reference() {
        let v = mel_exchange(10_000.0, 2.5).unwrap();
        let expect = 2.5 * 3.5 * 1.2 * 10_000.0 / 0.21 / 0.04 * 60.0 / 1_000_000.0;
        assert!((v - expect).abs() < 1e-6);
    }
}
