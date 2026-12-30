use std::collections::HashMap;

use sfe_core::digest::{keywords, similarity, summarize};

#[test]
fn tom_tat_chon_cau_chinh_va_giu_thu_tu_goc() {
    let text = "\
Hôm nay trời nhiều mây và mát mẻ ngoài công viên. \
Báo cáo tài chính quý bốn ghi nhận doanh thu tăng mạnh. \
Mọi người đi dạo buổi sáng sớm quanh hồ nước rộng. \
Phòng kế toán đã hoàn tất báo cáo tài chính và gửi ban giám đốc. \
Báo cáo tài chính năm nay vượt chỉ tiêu doanh thu đề ra.";

    let top = summarize(text, 2);
    assert_eq!(top.len(), 2);
    // The two sentences with the highest topic-keyword density are chosen in their original order.
    assert!(top[0].contains("quý bốn"));
    assert!(top[1].contains("vượt chỉ tiêu"));
}

#[test]
fn tom_tat_bo_cau_ngan_cat_cau_dai_va_khong_trung_lap() {
    let cau_ngan = "Ngắn quá đi thôi.";
    let cau_lap = "Hệ thống tìm kiếm tài liệu phản hồi nhanh chóng.";
    let cau_dai = "Đoạn chữ tiếng Việt có dấu lặp lại nhiều lần ".repeat(12);
    let text = format!("{cau_ngan}\n{cau_lap}\n{cau_lap}\n{cau_dai}");

    assert!(summarize(&text, 0).is_empty());

    let out = summarize(&text, 5);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0], cau_lap);
    assert_eq!(out[1].chars().count(), 300);
    assert!(cau_dai.starts_with(&out[1]));
}

#[test]
fn tom_tat_tach_cau_theo_dau_cau_va_xuong_dong() {
    let text = "Phiên bản 3.14 trên example.com chạy rất ổn định! Bạn đã thử chưa?\nDòng mới không có dấu chấm cuối vẫn là một câu đầy đủ";
    let out = summarize(text, 5);
    assert_eq!(
        out,
        vec![
            "Phiên bản 3.14 trên example.com chạy rất ổn định!",
            "Dòng mới không có dấu chấm cuối vẫn là một câu đầy đủ",
        ]
    );
}

#[test]
fn tu_khoa_bo_dau_loc_tu_hu_va_tinh_tan_suat_tuong_doi() {
    let kw = keywords("Hợp đồng và the Hợp Đồng đường đi a x.");
    // Remaining meaningful words: "hop"(2), "dong"(2), "duong"(1), "di"(1) -> total 6.
    assert!(!kw.contains_key("va"));
    assert!(!kw.contains_key("the"));
    assert!(!kw.contains_key("a"));
    assert!(!kw.contains_key("x"));
    assert_eq!(kw.len(), 4);
    assert!((kw["hop"] - 2.0 / 6.0).abs() < 1e-6);
    assert!((kw["dong"] - 2.0 / 6.0).abs() < 1e-6);
    assert!((kw["duong"] - 1.0 / 6.0).abs() < 1e-6);
    assert!((kw["di"] - 1.0 / 6.0).abs() < 1e-6);
    let total: f32 = kw.values().sum();
    assert!((total - 1.0).abs() < 1e-5);
}

#[test]
fn tuong_dong_cosin_voi_van_ban_cung_chu_de_va_khac_chu_de() {
    let empty: HashMap<String, f32> = HashMap::new();
    let a = keywords("Hợp đồng mua bán phần mềm quản lý kho hàng");
    let a_khong_dau = keywords("hop dong mua ban phan mem quan ly kho hang");
    let lien_quan = keywords("Hợp đồng phần mềm và hướng dẫn quản lý kho");
    let khac_chu_de = keywords("Công thức nấu phở bò truyền thống Hà Nội");

    assert_eq!(similarity(&empty, &a), 0.0);
    assert_eq!(similarity(&a, &empty), 0.0);
    assert_eq!(similarity(&empty, &empty), 0.0);

    // Identical texts have similarity 1 even when one side has no accents.
    assert!((similarity(&a, &a_khong_dau) - 1.0).abs() < 1e-6);

    let sim_near = similarity(&a, &lien_quan);
    let sim_far = similarity(&a, &khac_chu_de);
    assert!(sim_near > 0.5);
    assert_eq!(sim_far, 0.0);

    // An all-zero table must not produce NaN.
    let zero = HashMap::from([("rust".to_string(), 0.0)]);
    assert_eq!(similarity(&zero, &a), 0.0);
}

#[test]
fn khong_hoang_loan_voi_dau_vao_rong_da_byte_va_mot_megabyte() {
    assert!(summarize("", 3).is_empty());
    assert!(keywords("").is_empty());

    // Multibyte strings (emoji, Vietnamese, CJK) must truncate safely on character boundaries.
    let multi = "🚀Tiếng Việt 東京 ".repeat(40);
    let out_multi = summarize(&multi, 2);
    assert_eq!(out_multi.len(), 1);
    assert_eq!(out_multi[0].chars().count(), 300);

    // Input over 1 MB with no punctuation or line breaks.
    let big = "tài liệu ".repeat(110_000);
    assert!(big.len() > 1_000_000);
    let out_big = summarize(&big, 3);
    assert_eq!(out_big.len(), 1);
    assert_eq!(out_big[0].chars().count(), 300);
    let kw_big = keywords(&big);
    assert_eq!(kw_big.len(), 2);
    assert!((kw_big["tai"] - 0.5).abs() < 1e-5);
    assert!((kw_big["lieu"] - 0.5).abs() < 1e-5);

    // Multibyte string over 1 MB with no whitespace or punctuation.
    let no_space = "đ".repeat(600_000);
    assert!(no_space.len() > 1_000_000);
    let out_no_space = summarize(&no_space, 2);
    assert_eq!(out_no_space, vec!["đ".repeat(300)]);
    assert_eq!(keywords(&no_space).len(), 1);
}
