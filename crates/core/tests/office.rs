use std::io::Write;

use zip::write::SimpleFileOptions;

#[test]
fn reads_the_words_of_a_document() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    zip.start_file("word/document.xml", SimpleFileOptions::default()).unwrap();
    zip.write_all(br#"<w:document><w:body><w:p><w:pPr/><w:r><w:t>Xin &amp; ch</w:t></w:r><w:r><w:t xml:space="preserve">ao </w:t></w:r></w:p><w:p><w:r><w:t>hai</w:t><w:tab/><w:t/></w:r></w:p></w:body></w:document>"#).unwrap();
    zip.finish().unwrap();
    assert_eq!(sfe_core::office::text(&path).unwrap(), "Xin & chao \nhai\t\n");
    assert!(sfe_core::office::text(&d.path().join("a.doc")).is_err());
}
