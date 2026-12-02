# CrewWeave

**Các agent của bạn. Một đội ngũ thích ứng.**

[English](README.md) | Tiếng Việt

CrewWeave là runtime điều phối đội ngũ AI local-first, độc lập nhà cung cấp, viết bằng Rust. Hệ thống tự phát hiện CLI đã biết, khảo sát dự án, đề xuất model theo vai trò và quản lý quy trình có checkpoint, giới hạn lượt gọi, bằng chứng và nghiệm thu.

## Trạng thái

**Nền tảng phát triển sau merge PR #1 — chưa nghiệm thu production.** Các finding an toàn và tính đúng đắn từ independent review vẫn cần xử lý. Không vận hành live không giám sát hoặc coi CI xanh là phê duyệt phát hành. Xem [kế hoạch hoàn thiện từng bước](docs/PROJECT_COMPLETION_PLAN.md) và các giai đoạn ADEL/MBC/ARE/FEM.

**Ứng viên sản phẩm cho Windows x64 (chưa phát hành chính thức).** Đã có mã triển khai discovery, tích hợp Qoder native CLI v1.1.103 đã kiểm chứng trên Windows x64, các adapter tùy chọn/chỉ-phát-hiện, định tuyến theo heuristic, mock end-to-end, chạy live có phê duyệt, lưu checkpoint và nghiệm thu thủ công. CI trên macOS/Linux chỉ để kiểm tra tương thích mã nguồn, không phải nền tảng hỗ trợ phát hành. CLI chưa có adapter chỉ được phát hiện.

## Bắt đầu

~~~sh
cargo build
cargo run -- --help
cargo run -- init --goal "Lập kế hoạch phát triển dự án"
cargo run -- run --mock --goal "Tạo báo cáo mẫu"
~~~

Mock không gọi AI thật. Sau khi xem đường dẫn executable, chủ động cho phép kiểm tra metadata:

~~~sh
cargo run -- scan --probe codex,qoder,antigravity
cargo run -- models
cargo run -- recommend
cargo run -- providers disable qoder
cargo run -- providers enable qoder
~~~

Chạy thật chỉ sau khi kiểm tra quyền hạn, chính sách provider và tài khoản:

~~~sh
cargo run -- run --goal "Review repository and propose changes" --live codex --max-calls 3
cargo run -- status RUN_ID
cargo run -- accept RUN_ID --yes
~~~

Qoder cần thêm --native-review và bản native trên Windows; Antigravity chỉ dùng bàn giao cho người dùng tự thực hiện, --allow-manual không cho phép tự động gọi. Xem [Provider notes](docs/PROVIDERS.md) và lệnh crewweave diagnose antigravity FILE để kiểm tra JSON ngoại tuyến. Native review không tương đương sandbox read-only; chạy từ thư mục tạm với prompt giới hạn. Live chỉ chạy CLI đã được xác minh đường dẫn/fingerprint trước đó. Codex có thể trả về cửa sổ rate limit, Qoder có thể trả về price_factor; quota chưa truy vấn được giữ ở trạng thái unknown; số lượt gọi không phải giới hạn tiền/credit tuyệt đối. Chỉ tạo bản thảo hoặc patch text, chưa tự áp dụng code. Kiểm chứng thực tế phải thực hiện trên thiết bị của người dùng.

## Tài liệu

- [Mục tiêu](docs/PROJECT_BRIEF.md)
- [Kiến trúc](docs/ARCHITECTURE.md)
- [Adapter contract](docs/ADAPTER_CONTRACT.md)
- [Roadmap](docs/ROADMAP.md)
- [Provider notes](docs/PROVIDERS.md)
- [Verification](docs/VERIFICATION.md)

Người duy trì: [Mạnh Tường (@nmtuong97)](https://github.com/nmtuong97). Giấy phép [MIT](LICENSE).

## Adapter ngoài

Hỗ trợ giao thức thử nghiệm [External Adapter v1](docs/EXTERNAL_ADAPTERS.md). Chỉ định `--adapter ID=/duong/dan/tuyet/doi` ở mỗi lệnh để thêm executable tin cậy mà không cần biên dịch lại CrewWeave. Bỏ tham số này để loại adapter khỏi danh sách đủ điều kiện. Chạy thật phải chấp thuận quyền native và thủ công; không tự tải hay thực thi chương trình không rõ nguồn gốc. Khi workflow bị chặn, runtime tạo báo cáo `NEEDS_T3.md` để người dùng hoặc kiến trúc sư xử lý.
