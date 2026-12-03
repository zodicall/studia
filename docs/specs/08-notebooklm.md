# SPEC-08 Studia NotebookLM uygulama planı

NotebookLM, Studia’da açıkça seçilen bir AI sağlayıcısı olur. NotebookLM ders kaynaklarını işler ve içerik üretir. Studia dersleri, quiz ve deneme oturumlarını, yanlışları, Leitner ve FSRS tekrarlarını, çalışma planını ve istatistikleri yerel SQLite üzerinden yönetir. Aynı çalışma alanı GUI, TUI ve yetkili Telegram sohbetinde kullanılabilir. Kaydedilmiş içerikle bağlantı olmadan da çalışılabilir.

Plan, kişisel Google AI Pro hesabıyla yerel kullanım varsayımı üzerine kuruludur. Ders başına bir defter, kullanıcı tarafından açılan otomatik kaynak eşitleme ve Studio çıktılarının Studia’ya alınması kapsam içindedir.

## 1. Sağlayıcı ve bağlantı

Tam çalışma modu, yerelde çalışan topluluk `notebooklm-mcp` sunucusunu kullanır. Sunucu, Google hesabının erişebildiği defter, kaynak, sohbet ve Studio araçlarını sunar. Google’ın resmî MCP sunucusu önizlemede defter ve kaynak yönetimi sağlıyor. Sohbet ve Studio üretimi yol haritasında. İlk uygulama tek sunucu sözleşmesiyle ilerler. Google bu işlemleri yayımladığında resmî bağlantı ayrı bir uygulama olarak değerlendirilebilir. [Topluluk MCP araçları](https://github.com/jacob-bd/gemini-notebook-mcp-cli/blob/main/docs/MCP_GUIDE.md) · [Google MCP](https://developers.google.com/notebook/docs/mcp) · [Google yol haritası](https://developers.google.com/notebook/docs/roadmap)

- `src/config.rs` içine `AiProvider::NotebookLm` ve doğrulanan NotebookLM ayarları eklenir. `STUDIA_AI_PROVIDER=notebooklm` açık seçimdir. Mevcut `auto` sağlayıcı sırası korunur.
- `src/notebooklm.rs` MCP bağlantısını, araç argümanlarını, yanıt çözümlemeyi ve hata türlerini kapsar. Rust 1.89 ile derlenen bir `rmcp` sürümü seçilir. Yerel `stdio` için Studia alt süreci doğrudan başlatır. El sıkışmasından sonra `tools/list` ile araç adları ve desteklenen argümanlar okunur. Uyumlu topluluk sunucusu sürümü canlı doğrulamadan sonra kurulum belgesine yazılır. [Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk)
- Studia’nın başlattığı her süreçte seçilen profil doğrulanır. Profil değiştirme, sunucu sürecinin tamamına etki ettiği için çalışan işler sürerken hesap sabit tutulur. Profil geçişi tamamlandığında defter erişimi yeniden doğrulanır. Bağlı çalışma alanı başka hesaba otomatik taşınmaz. [MCP profil davranışı](https://github.com/jacob-bd/gemini-notebook-mcp-cli/blob/main/docs/MCP_GUIDE.md#profiles--aliases-2-tools)
- Mevcut yerel Streamable HTTP sunucusu da seçilebilir. Etkin hesabı ve sunucu seçeneklerini o sürecin sahibi yönetir. Yerel dosya yükleme ve indirme, Studia ile sunucu aynı dosya sistemindeki yolu kullanabiliyorsa açılır. Telegram dinleyicisi aynı makinede yerel bağlantıyı kullanabilir. [HTTP bağlantısı ve dosya yolları](https://github.com/jacob-bd/gemini-notebook-mcp-cli/blob/main/docs/REMOTE_MCP.md)

## 2. Ayarlar ve komutlar

GUI ve TUI’daki **AI Ayarları → NotebookLM** bölümü aynı ayar modelini kullanır. Uygulama genelindeki sağlayıcı ve bağlantı tercihleri mevcut `.env` düzenine, ders–defter eşleşmeleri ve eşitleme tercihleri SQLite’a yazılır. `.env.example` desteklenen Studia değişkenlerini örnekler. Telegram dinleyicisi aynı çalışma alanından yapılandırmayı okur. [Mevcut ayar modeli](../../src/modals.rs) · [GUI ayarları](../../src/gui/modals/ai_settings.rs) · [Ayar yükleme](../../src/config.rs)

| Bölüm | Alanlar ve davranış |
|---|---|
| Bağlantı | Yerel `stdio`, çalıştırılabilir dosyanın yolu veya mevcut yerel HTTP adresi. **Bağlantıyı Test Et** sunucu sürümünü, etkin profili, defter erişimini ve bulunabilen araçları gösterir. Test defter ya da içerik oluşturmaz. |
| Hesap | Kayıtlı profil seçimi, oturum durumu ve tarayıcıda yeniden giriş. Google oturumu MCP profilinde kalır. Profil değişikliği çalışan işlerin bitiminde uygulanır. |
| Ders | Mevcut defteri seçme veya yeni defter oluşturma, dosya önizlemesi, dosya türleri, otomatik eşitleme, elle eşitleme ve yönetilen kaynakların durumu. |
| Üretim | Varsayılan çıktı dili, sorgu ve aktarım zaman aşımı, eşzamanlı sorgu sınırı ve Studio çıktı klasörü. Destekleniyorsa defter bazında sohbet amacı ve yanıt uzunluğu. |
| Gelişmiş | Studia’nın yönettiği süreç için geçerli araç ve grup filtreleri, tanılama düzeyi ve uygun kurulumlarda Enterprise uç noktası, proje ve bölge. Tespit edilen eksik yetenek, etkilediği komutun yanında gösterilir. |

Sunucu düzeyindeki alanlar belgelenmiş karşılıklarına bağlanır. Bunlar `NOTEBOOKLM_HL`, `NOTEBOOKLM_QUERY_TIMEOUT`, `NOTEBOOKLM_ASYNC_QUERY_MAX_INFLIGHT`, `NOTEBOOKLM_ALLOWED_FILE_DIRS`, `NOTEBOOKLM_DOWNLOAD_DIR` ve araç filtrelerini kapsar. Studia’daki işlem zaman aşımı ile sunucunun sorgu zaman aşımı ayrı alanlardır. Sunucu yeniden başlatması isteyen ayarlar iş sona erince uygulanır ve araç listesi yenilenir. [MCP ayarları](https://github.com/jacob-bd/gemini-notebook-mcp-cli/blob/main/docs/MCP_GUIDE.md#configuration)

CLI için `studia notebooklm status`, `studia notebooklm bind <ders>` ve `studia notebooklm sync <ders>` eklenir. `sync` varsayılan olarak yapılacak değişiklikleri listeler, `--apply` ile uygular. `doctor` kurulum, oturum, araç ve erişim sorununu ayırır. Telegram’da mevcut ders ve çalışma komutları geçerlidir. `/notebooklm` bir durum özeti gösterir. Sunucu yolu ve profil yönetimi masaüstü ayarlarıyla yapılır. [Mevcut CLI ayrıştırıcısı](../../src/main.rs) · [Telegram komutları](../../src/bot.rs)

## 3. Ders defteri ve kaynak eşitleme

1. Studia `resources/<ders>/` altında mevcut kaynak keşfini kullanarak PDF, DOCX, Markdown ve TXT dosyalarını listeler. Gerçek dosya yolu hem çalışma alanı hem seçili ders kökü içinde doğrulanır. `course.json`, sınav bankası, gizli dosyalar ve uygulama verileri yükleme listesinin dışında kalır. İlk ekranda uzak defterin mevcut kaynakları ve Studia’nın göndereceği dosyalar görünür. [Kaynak keşfi](../../src/sources.rs)
2. Kullanıcı bir defter bağlar ve eşitlemeyi onaylar. PDF ve DOCX orijinal dosya olarak, metin dosyaları doğrulanan sunucu yeteneğine göre dosya veya içerik olarak gönderilir. Dosya aktarımı yerel metin çıkarma önbelleğinin boyut sınırından bağımsızdır. Gönderimden önce hedefin bilinen dosya ve içerik sınırları kontrol edilir.
3. Otomatik eşitleme, açıldığı derste AI kullanımı öncesinde ve kaynak yenilemesi sonrasında arka planda çalışır. Çalışma alanının dosya kilidi, GUI ve Telegram ayrı süreçlerde çalışırken yazma işlemlerini sıralar. SQLite ilerleme kaydını tutar. Ağ çağrısı sırasında veritabanı işlemi açık tutulmaz.
4. Dosya sürümü içerik özetiyle tanınır. İş durumları `bekliyor`, `gönderiliyor`, `işleniyor`, `hazır`, `hatalı` ve `sonucu belirsiz` olur. Sunucu kimliği döndürürse kaydedilir. Zaman aşımı veya çökme sonrasında defter, kayıtlı kimlik ve aktarım için üretilen kararlı kaynak etiketiyle karşılaştırılır. Kesin eşleşme bulunursa iş devralınır. Sonuç belirsizse kullanıcıya yeniden deneme veya var olan kopyayı eşleştirme seçeneği sunulur.
5. Yerel dosya değiştiğinde eski hazır sürüm kullanılabilir. Yeni sürüm hazır olunca Studia’nın sorgu kaynak listesi yeni kimliği kullanır. Düzenli sorgu ve Studio işlemleri, desteklenen araçlarda etkin kaynak kimliklerini açıkça gönderir. Sunucu kaynak filtresini sunmuyorsa sürüm çakışması gösterilir ve iki sürümü birden kullanacak işlem bekletilir. Yerelde silinen dosya bir sonraki eşitlemede kayıp olarak işaretlenir. Google tarafında kaldırma yalnızca Studia’nın yönettiği kaynak için kullanıcı onayıyla yapılır.

Google’ın Pro kapasitesi hesap başına 500 defter ve defter başına 300 kaynak. Önizleme REST API’sindeki 20 dosya yükleme/dakika ve 200 MiB sınırları resmî `UploadSource` sözleşmesine aittir. Topluluk bağlantısında Studia sunucunun bildirdiği sınırları ve yeniden deneme süresini işler. Kaynak kapasitesi dolduğunda kuyruk durur, bekleyen dosyalar görünür ve kullanıcı hedef defteri değiştirebilir. Pro için sohbet ve Studio kullanımı Google’ın hesap bazlı kapasitesine bağlıdır. Studia kalan hakkı ancak sunucu bildirirse sayısal gösterir. [Google API kotaları](https://developers.google.com/notebook/docs/rate-limits) · [NotebookLM kullanım limitleri](https://support.google.com/gemininotebook/answer/17670842)

### Yerel kayıtlar

| Kayıt | İçerik |
|---|---|
| `notebooklm:binding:…` | Ders kimliği, sağlayıcı bağlantısı ve özetlenmiş profil anahtarı, defter kimliği, otomatik eşitleme ve dosya türü tercihleri. |
| `notebooklm:sources:…` | Defter bağlamına göre göreli yol, içerik özetini taşıyan aktarım etiketi, uzak kaynak kimliği, sürüm sırası ve hazır olma durumu. |
| Studio iş ve içe aktarma anahtarları | Sonucu belirsiz oluşturma isteği, uzak çıktı kimliği ve içe aktarım kaydı. Quiz ve kart içe aktarımı kendi kayıtlarıyla aynı SQLite işlemi içinde işaretlenir. |
| Cevap atıfları | Sağlayıcının döndürdüğü kaynak kimliklerinden bulunan kaynak başlıkları cevabın altında gösterilir. Sor geçmişi bu başlıkları cevapla birlikte saklar. |

Bu kayıtlar [Store](../../src/store.rs) içindeki mevcut SQLite `state` tablosunda tutulur. Eski çalışma dosyaları yeni bağlantı tanımlanmadan da açılır. Defter veya hesap değişiminde eşitleme kapsamı yeni bağlantıya bağlı olarak oluşturulur. Mevcut quiz, kart, tarihçe ve puan kayıtlarının sahipliği ders bazında kalır.

## 4. Studia işlerinin kapsamı

| Mevcut iş | NotebookLM yolu ve Studia sonucu |
|---|---|
| `Answer`, `LessonChat`, `DenemeCoach` | `notebook_query` üzerinden cevap, ardından mevcut sohbet ekranı ve kaynak atıfları. Ders takibi, deneme analizi ve genel Sor konuşmaları ayrı bağlam taşır. Geçmişin son gerekli turları kullanılır. |
| `Lesson` | Ders anlatımı ve kazanım testi tek doğrulanan ders çıktısına dönüştürülür. Kaydedilen ders içeriği mevcut akışta yeniden açılabilir. |
| `Quiz`, kazanım, `ReviewVariations` | Konu, adet, kursun 4–5 şık kuralı ve mevcut soru şeması korunur. Tekrar varyasyonu özgün soru kimliğiyle eşleştirilir. |
| `Deneme` | Kullanılabilir kayıtlı sınav bankası mevcut önceliğiyle açılır. Üretim gerektiğinde kategori dağılımı, adet ve şık kuralı uygulanır. Sonuç mevcut deneme oturumuna girer. |
| `Vocab`, `GenerateFlashcards` | Kavram kartı, Anki ve FSRS için mevcut kart şemaları kullanılır. Uygulama kartı kaydeder ve tekrar tarihini hesaplar. |
| `CuotibenAnalyze`, `RepairLeech` | Yalnız ilgili yanlış veya kart bağlamı gönderilir. Eksik bilgi kartı, sınav tekniği notu ve kart onarımı mevcut kurallarla işlenir. |
| `GeneratePlan`, `PlanChat`, `PlanAdapt`, AI Koçu | Ders hedefleri, ilgili görevler ve gerekli ilerleme özeti üzerinden plan veya öneri üretilir. Komut, gün ve açık görevler doğrulanır. Plan değişiklikleri mevcut önizleme ve onaydan geçer. |
| Açıklama ve ders çevirisi | İlgili metin ve hedef dil NotebookLM’e gönderilir. Mevcut çeviri önbelleği kullanılır. |
| NotebookLM Studio | Quiz, kart, çalışma rehberi ve sesli özet için `studio_create`, `studio_status` ve `download_artifact`. Quiz ve kart çıktısı doğrulanır ve mevcut Studia biçimine alınır. Rehber ve sesli özet bağlı dersin çıktısı olarak açılır. Uyumlu bir Studio çıktısı aynı uzak kimlikle ikinci kez içe alınmaz. |
| Yerel uygulama işlevleri | Kayıtlı soru çözme, orijinal tekrar, doğru cevap hesabı, boş ve yanlış sayısı, FSRS ve Leitner, Anki dışa aktarımı, elle plan düzenleme, oturum devamı, istatistik, Pomodoro ve günlük Telegram bildirimi mevcut yerel bileşenlerle çalışır. |

[İş türleri ve sonuçlar](../../src/bot.rs) · [Soru ve kart şemaları](../../src/ai.rs) · [FSRS](../../src/fsrs_engine.rs) · [MCP Studio ve indirme](https://github.com/jacob-bd/gemini-notebook-mcp-cli/blob/main/docs/MCP_GUIDE.md#studio-content-8-tools)

## 5. Ortak AI yürütme ve hata davranışı

- `JobKind` ve mevcut `prepare_job_in` / `save_job_in` akışları korunur. Yürütme noktasına ders kimliği, iş türü, dil, istek ve çıktı şeması taşınır. NotebookLM hazır uzak kaynak kimliklerini kullanır. Mevcut diğer sağlayıcılar yerel metin bağlamıyla çalışır. İlk değişiklik, bu noktaya GUI/TUI ve Telegram’ı, ardından ayrı çağrı kullanan koç ve çeviriyi bağlamaktır. [GUI ve TUI işleri](../../src/app.rs) · [Telegram hazırlama ve kaydetme](../../src/bot.rs)
- NotebookLM sohbeti katı JSON şeması garantisi vermediği için Studia yanıt zarfını açar, mevcut ayrıştırıcılarla biçimi ve iş kurallarını doğrular. İlk çıktı biçimden saparsa aynı sağlayıcıyla bir düzeltme denemesi yapılabilir. İkinci çıktı da doğrulanamazsa iş hata verir. Mevcut içerik ve plan durumu güvenle kullanılabilir. Büyük denemeler canlı doğrulamaya göre kategori bazlı parçalara ayrılabilir. Tam sayı, dağılım ve şık denetimi birleştirilmiş sonuçta yapılır.
- Belgeye dayalı işlerde etkin ve hazır kaynaklar gerekir. Çeviri ve planlama gibi görevlerde gönderilecek asgari yerel bağlam ayrı belirlenir. Boş defter davranışı canlı denemede doğrulanır. Sağlayıcı bağlamla bile işlemi kabul etmiyorsa ekran gereken önkoşulu gösterir.
- Profil, defter veya ders değişse de arka plan işi başladığı bağlamla ilişkilendirilir. Geç yanıt başka derse kaydedilmez. İptal Studia tarafında sonuç kaydını durdurur. Google tarafında başlatılmış Studio işi tamamlanırsa son durumu görünür ve kullanıcı içe almayı ayrıca seçebilir.
- Oturum süresi dolması, deftere erişim kaybı, eksik araç, kota, zaman aşımı ve geçersiz model çıktısı ayrı TR/EN mesajlarıyla gösterilir. Kota veya oturum hatasında iş aynı sağlayıcıda bekler. Yeni üretim, yükleme veya silme işleminin sonucu belirsizse yeniden başlamadan önce uzlaştırma yapılır. Kullanıcı başka sağlayıcıyı AI Ayarları’ndan seçebilir.
- Yerel süreç yalnız gerekli ortam değişkenlerini alır. Google oturum verileri MCP profilinde tutulur. AI ve Telegram anahtarları alt sürece aktarılmaz. Günlüklerde iş kimliği ve temizlenmiş hata bilgisi yer alır. Belgeler, komut çıktıları ve model yanıtları veri olarak işlenir. Araç seçimini Studia’nın iş türü belirler. Telegram’ın mevcut yetkili sohbet kontrolü tüm NotebookLM komutlarına da uygulanır. Ekranlar hesaba açık işlemleri keşif sonucuna göre sunar. [Mevcut güvenlik sözleşmesi](07-security-and-stability.md)

## 6. Geliştirme sırası ve teslim ölçütleri

| Aşama | Teslim | Kabul ölçütü |
|---|---|---|
| 1. Canlı sözleşme doğrulaması | Seçilen MCP sürümü, el sıkışması, profil ve araç matrisi. Küçük bir deneme defterinden kişisel veri içermeyen örnek yanıtlar. | Google hesabının izin verdiği ölçüde PDF ve metin kaynağı işlenir, gerçek bir atıflı yanıt alınır, dört ve beş şıklı quiz, kart, plan ve çeviri örnekleri ayrıştırılır. Studio quiz ve kart indirme biçimleri doğrulanır. Desteklenmeyen yetenekler kayda geçer. |
| 2. Bağlantı, ayarlar ve eşitleme | Yerel bağlantılar, GUI/TUI ayarları, CLI, `doctor`, SQLite durum kayıtları ve dosya işlemleri. | Aynı ders ikinci eşitlemede sıfır tekrar yükleme yapar. Değişen dosya yeni sürüm olur. Sonucu belirsiz aktarım uzlaştırma adımına gider. Profil değişimi başka hesapta sessizce defter kullanmaz. |
| 3. Çalışma işlerinin tamamı | Ortak AI yürütücüsü, atıf gösterimi ve tüm mevcut sağlayıcı işlerinin NotebookLM karşılığı. | GUI, TUI ve Telegram’ın sunduğu her AI komutu doğru ders ve profil bağlamında çalışır. Beş şıklı deneme, yanlış varyasyonu, Anki, FSRS, koç, plan onayı ve çeviri uçtan uca doğrulanır. |
| 4. Studio ve yayın hazırlığı | Çıktı oluşturma, durum takibi, indirme ve içe aktarma. TR/EN kurulum ve hata giderme belgeleri. | Quiz ve kart çift içe alınmaz. Başarısız iş kayıtlı içeriği bozmaz. Mevcut sağlayıcılar, çalışma alanları ve çevrimdışı akışlar gerileme testlerinden geçer. |

Otomatik doğrulama, sahte MCP süreciyle başarılı yanıt, eksik araç, bozuk JSON, kaynak kapsamı, kota, iptal ve zaman aşımı senaryolarını kapsar. SQLite testleri eski veritabanı geçişini ve iki sürecin aynı yüklemeyi sahiplenmesini sınar. Rust 1.89 ve mevcut Windows, Linux ve macOS hattında `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` ve `cargo test --locked` çalıştırılır. GUI özellikleri ayrıca derlenir ve ayarlar ile eşitleme akışı doğrulanır. Gerçek hesapla yapılan testler kişisel kota ve oturum gerektirdiği için varsayılan CI dışında tutulur. [Mevcut sürüm ve CI sözleşmesi](06-release-hygiene-ci.md)

Tamamlanma ölçütü, NotebookLM seçiliyken Studia’nın mevcut AI işlerinin hesapta kullanılabilir NotebookLM yetenekleriyle yürütülmesi, sonuçların aynı yerel çalışma akışlarına kaydedilmesi ve sağlayıcı kaynaklı eksik yeteneklerin arayüzde açıkça gösterilmesidir.
