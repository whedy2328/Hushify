# Hushify · v1.0.0

[English](../README.md) · Türkçe

Rust ile yazılmış hafif, yerel Windows aracı: başka bir uygulama ses çaldığında Spotify'ı otomatik duraklatır, sessizlikte sürdürür. Kompakt arayüz, uygulama filtreleri, sistem tepsisi, çoklu dil ve EcoQoS. Hesap, telemetri veya ek çalışma zamanı yoktur.

## İndir

[Windows x64 için Hushify v1.0.0](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Arşivi yazılabilir bir klasöre çıkarıp `hushify.exe` dosyasını çalıştırın. Güncellemeden önce eski sürümü tepsiden kapatıp dosyaları değiştirin. Ayarlar korunur. EXE imzasızdır.

ZIP yalnızca çalıştırılabilir dosyayı içerir; simge ve çeviriler gömülüdür. Ayar dosyaları tercihler kaydedildiğinde oluşturulur.

## Kullanım

- **Otomatik duraklatma:** etkinleştirip uygulayın. Hushify yalnız kendi duraklatmasını sürdürür; ses geçişlerini Spotify yönetir.
- **Başlangıç:** Hushify gizli başlayabilir. Otomatik oynatma zaten açık Spotify'ı bekler; Spotify'ın kendi başlangıç ayarını ayrıca yapılandırın.
- **Filtreler:** EXE adlarını virgülle ayırın. Hariç tutma önceliklidir; boş izin listesi diğer uygulamaları kabul eder. Gri örnekler kural değildir.
- **Sık kesintiler:** bir uygulamanın bir saniyedeki üç duraklatması ön planda iletişim kutusu açar. Hariç tutmaya siz karar verirsiniz.
- **Dil:** ilk açılışta Windows dili algılanır; desteklenmiyorsa İngilizce kullanılır. İki pencerede de 14 dil bulunur ve seçim kaydedilir.
- **Çıkış:** pencere veya tepsiden; pencereyi gizlemek izlemeyi sürdürür.
- **Tema:** arayüz ve dil menüsü Windows uygulamalarının açık veya koyu temasını otomatik olarak izler.

Sabit %0,01 eşik, 50 ms örnekleme, ek bekleme yok. Tepki süresi Windows ve Spotify'a bağlıdır. EcoQoS ve düşük öncelik; gecikme sorunlarında `hushify.exe --normal-priority` kullanın. Windows medya oturumu olan yerel Spotify masaüstü gerekir. Web Spotify ve uzak Spotify Connect desteklenmez. Ses kaydedilmez, aktarılmaz veya değiştirilmez.

## Derleme

Windows üzerinde Rust stable: `cargo test --locked` ve `cargo build --locked --release`. [Çeviri kataloğu](../locales/catalog.txt).
