# CrewWeave

**Các agent của bạn. Một đội ngũ thích ứng.**

[English](README.md) | Tiếng Việt

CrewWeave là dự án mã nguồn mở local-first, độc lập nhà cung cấp, hướng tới tự khám phá coding agent CLI trên thiết bị, xây dựng đội ngũ AI theo từng dự án và đề xuất model phù hợp cho từng loại công việc.

## Mục tiêu

- Tự phát hiện CLI được hỗ trợ và truy vấn model khả dụng bằng giao diện chính thức.
- Khảo sát dự án, xây dựng vai trò chuyên môn, lựa chọn model theo năng lực, chất lượng, chi phí và quota.
- Thêm, tắt hoặc thay thế provider thông qua adapter mà không sửa core nghiệp vụ.
- Kiểm chứng sản phẩm bằng bằng chứng, bảo toàn trạng thái và quyền quyết định của người dùng.
- Không trích xuất token, né chính sách hay biến CLI thành proxy model.

## Trạng thái

**Khởi tạo / chưa đạt MVP.** Rust scaffold mới chỉ hỗ trợ help và version. Discovery, adapter, định tuyến model, điều phối và phục hồi chưa được triển khai. Chưa có provider nào được chứng nhận tích hợp.

## Chạy thử

Cần Rust stable, Cargo và Git.

```sh
git clone https://github.com/nmtuong97/crew-weave.git
cd crew-weave
cargo run -- --help
cargo test --locked
```

## Tài liệu

- [Mục tiêu dự án](docs/PROJECT_BRIEF.md)
- [Kiến trúc](docs/ARCHITECTURE.md)
- [Hợp đồng adapter](docs/ADAPTER_CONTRACT.md)
- [Lộ trình](docs/ROADMAP.md)
- [Quy trình đóng góp](CONTRIBUTING.md)

Tài liệu tiếng Anh là bản chuẩn; bản tiếng Việt cần cập nhật theo thay đổi nội dung gốc.

Người duy trì: [Mạnh Tường (@nmtuong97)](https://github.com/nmtuong97). Giấy phép [MIT](LICENSE).
