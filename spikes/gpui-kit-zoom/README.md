# Thử component gpui-kit trong node khi zoom

Mã thử nghiệm cho [issue 15](https://github.com/alexnguyen03/gpui-flow/issues/15), không phải API của thư viện. Dùng gpui 0.3.0, gpui-component 1.1.0 và crate `gpui-flow` ở nhánh `feat/interactive-flow`.

![So sánh ba cách ở zoom 2 và 0.5](docs/zoom.png)

## Kết luận

**Giữ cách zoom hiện tại (đổi cỡ rem) cho v0.1.0.** Hai crate build và chạy chung được. Thao tác đúng ở mọi mức đã thử, phần lớn component co giãn đúng kích thước, và nếu sau này gpui có scale thật thì node viết bằng `props.px()` và rem không phải sửa.

Trước khi phát hành nên làm hai việc:

1. Bỏ hằng số `REM = 16` trong `canvas.rs`, lấy `window.rem_size()`. Xem [bản vá](patches/gpui-flow-window-rem.patch); còn thiếu bước đo lại node khi app đổi cỡ chữ lúc đang chạy.
2. Ghi vào tài liệu của `NodeProps`: dùng `props.px()` hoặc rem, đừng tự nhân với `props.zoom`, và bọc component trong `.occlude()`.

## Kích thước

`MEASURE=1`, đo ở zoom 0.25, 0.5, 0.75, 1, 1.5, 2, 3. "Đúng" là kích thước chia cho zoom không đổi, lệch khoảng 1 pixel do làm tròn.

| Component | Khung ngoài | Phần không co giãn | Sửa được từ node |
| --- | --- | --- | --- |
| Button | Đúng | Bo góc | Được |
| Checkbox | Đúng | Bo góc | Không thấy cách |
| Radio | Đúng | Không đáng kể | Không cần |
| Slider | Đúng | Viền | Không cần |
| Select, Input | Đúng | Padding ngang, bo góc | Được |
| Textarea | Sai: cao 56 ở zoom 0.5, 29 ở zoom 2, đúng ra là 38 | Padding, bo góc | Chỉ bo góc |
| Progress | Sai: luôn cao 8 pixel | Chiều cao, bo góc | Được chiều cao |
| Switch | Sai: luôn 36x20 pixel | Tất cả | Không |

- Menu của Select co giãn theo node và nằm đúng chỗ. Viền, vòng focus và bóng đổ giữ nguyên độ dày.
- Node chỉ được đo ở zoom 1. Khi bên trong có phần không co giãn, chiều cao vẽ ra lệch với chiều cao đã đo, nên đầu edge lệch khỏi handle (thấy trong ảnh ở zoom 2).
- Với `FONT=14`, node vẫn vẽ theo 16px, nên Input trong node cao 32 còn Input ngoài node cao 28 ở zoom 1. Bản vá ở trên đưa cả hai về 28; với cỡ 16 kết quả không đổi.

## Thao tác

`ui.py` bấm và gõ bằng xdotool.

| Thao tác | Zoom 0.5, 1, 2 |
| --- | --- |
| Bấm Button, Checkbox, Switch | Đúng, kể cả sát mép Switch |
| Kéo Slider | Đúng |
| Mở Select, chọn bằng phím và chuột | Đúng |
| Đặt con trỏ, gõ, xóa, bôi đen, bấm đúp trong Input | Đúng, giống Input ngoài node (có thử thêm zoom 3) |
| Backspace, phím cách, mũi tên trong Input | Không xóa node, không pan, không dời node |
| Lăn chuột trên component | Không zoom flow (vì có `.occlude()`) |

Bỏ `.occlude()` (`NO_OCCLUDE=1`, zoom 1) thì component vẫn nhận bấm, nhưng node cũng nhận theo và bôi đen chữ trong Input sẽ kéo cả node.

Kéo bôi đen bắt đầu từ phần padding của Input thì không chọn được chữ. Input nằm ngoài node cũng vậy, nên đó là hành vi của gpui-kit.

## Các cách xử lý

| Cách | Được gì | Cái giá |
| --- | --- | --- |
| Giữ nguyên, sửa tay trong node (`REFINE=1`) | Button, Select, Input, Progress gần như đúng | Người dùng phải nhân từng chỗ; Switch và Textarea vẫn sai |
| Gửi PR cho gpui-kit đổi `px` sang rem | Switch, Textarea, Progress đúng cho mọi app đổi cỡ chữ | Phụ thuộc họ duyệt; `Size::input_px()` là API công khai trả về `Pixels`, đổi kiểu sẽ làm hỏng code khác. Chưa làm thử |
| Thêm scale thật vào gpui ([bản vá](patches/gpui-content-scale.patch), 2 tệp, khoảng 130 dòng) | Giống hệt zoom 1, cả bo góc, viền, bóng và chỗ xuống dòng. Mọi thao tác ở bảng trên đúng ở zoom 0.5 và 2 | Phải được gpui nhận, hoặc mỗi app tự thêm `[patch.crates-io]`; crate trên crates.io không kèm bản vá được |

Hướng lâu dài là đề xuất bản vá cuối cho gpui. Bản vá còn thô: chưa đổi tọa độ khung của bộ gõ (IME), cảm ứng, kéo thả tệp, và vị trí trong sự kiện bấm được tính theo hệ của node.

## Chạy

```sh
cd spikes/gpui-kit-zoom
cargo run --release                 # ZOOM=2, FONT=14, REFINE=1, NO_OCCLUDE=1
MEASURE=1 cargo run --release       # in khung từng component
python3 ui.py 0.5 thu :21           # cần Xvfb, xdotool, ImageMagick
```

Để thử scale thật: chép mã gpui 0.3.0 ra ngoài và áp `patches/gpui-content-scale.patch`, áp `patches/gpui-flow-content-scale.patch` ở gốc repo, rồi thêm `[patch.crates-io] gpui = { path = "..." }` vào `Cargo.toml` của thư mục này.

## Chưa thử

- Windows, macOS, GPU thật, màn hình tỉ lệ khác 1, pinch và bộ gõ tiếng Việt. Tất cả chạy trên Linux với Xvfb và Vulkan phần mềm.
- Bấm Radio có đổi trạng thái (trong app thử nó luôn đang chọn), gõ trong Textarea, và các component khác: Tabs, Table, DatePicker, Editor, Dialog, Tooltip.
- Backend `gpui-fast` của gpui-kit và hiệu năng khi có nhiều node chứa component.
