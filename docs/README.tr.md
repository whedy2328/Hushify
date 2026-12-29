<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Türkçe

Rust ile yazılmış hafif, yerel Windows aracı: başka bir uygulama ses çaldığında Spotify'ı otomatik duraklatır, sessizlikte sürdürür. Kompakt arayüz, uygulama filtreleri, sistem tepsisi, çoklu dil ve EcoQoS. Hesap, telemetri veya ek çalışma zamanı yoktur.

> [!NOTE]
> **Yapay zekâ ile vibe coding projesi.** Hushify, [whedy2328](https://github.com/whedy2328) tarafından tasarlanmış, yönlendirilmiş ve test edilmiş, **ChatGPT** yardımıyla geliştirilmiştir.

## İndir

[Windows x64 için Hushify v1.0.0](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

`hushify.exe` dosyasını yazılabilir bir klasöre indirip çalıştırın. Güncellemeden önce eski sürümü tepsiden kapatıp EXE dosyasını değiştirin. Ayarlar korunur. EXE imzasızdır.

Simge ve çeviriler EXE dosyasına gömülüdür. Ayar dosyaları tercihler kaydedildiğinde oluşturulur.

## Kullanım

- **Otomatik duraklatma:** Hushify Spotify'ı otomatik olarak duraklatır, Windows sistem seslerini yok sayar ve yalnız kendi duraklatmasını sürdürür.
- **Başlangıç:** Hushify gizli başlayabilir. Otomatik oynatma, Spotify daha sonra elle başlatılsa bile süresiz bekler; Hushify Spotify'ı kendi başlatmaz.
- **Filtreler:** EXE adlarını virgülle ayırın. Hariç tutma önceliklidir; boş izin listesi diğer uygulamaları kabul eder. Gri örnekler kural değildir.
- **Uygulama seçimi:** çalışan EXE dosyalarını aramak ve birden fazla uygulama eklemek için filtrenin yanındaki `+` düğmesine tıklayın. Adları elle de girebilirsiniz; Uygula seçimi kaydeder.
- **Ayarları sıfırlama:** onaydan sonra filtreler ve başlangıç dahil varsayılan ayarlar geri yüklenir; dil ve mevcut günlükler korunur.
- **Sık kesintiler:** Aynı uygulamadan gelen dört hızlı duraklama hemen ön planda bir iletişim kutusu açar. Algılama aralığı gecikme ayarlarına uyarlanır. Karar verene kadar uygulama geçici olarak yok sayılır; onaysız kalıcı hariç tutma yapılmaz.
- **Dil:** ilk açılışta Windows dili algılanır; desteklenmiyorsa İngilizce kullanılır. İki pencerede de 14 dil bulunur ve seçim kaydedilir.
- **Çıkış:** Pencere veya tepsiden çıkın. Tepsiye küçültme açıksa X pencereyi gizler; kapalıysa Hushify'ı sonlandırır.
- **Tema:** arayüz ve dil menüsü Windows uygulamalarının açık veya koyu temasını otomatik olarak izler.
- **Güncellemeler:** Başlangıçta bir kez veya elle GitHub kontrol edilir, yeni sürüm için Windows bildirimi gösterilir. Otomatik güncellemeler varsayılan olarak kapalıdır; açılırsa EXE SHA-256 ile doğrulanır ve pencere küçültüldüğünde veya gizlendiğinde yüklenir.

Gelişmiş ayarlarda hassasiyet, minimum ses süresi, sessizlik beklemesi ve filtreleri ayarlayın. Varsayılan: %0, minimum ses 0 ms, sessizlik 0 ms; örnekleme 50 ms. Tepki süresi Windows ve Spotify'a bağlıdır. EcoQoS ve düşük öncelik; gecikme sorunlarında `hushify.exe --normal-priority` kullanın. Windows medya oturumu olan yerel Spotify masaüstü gerekir. Web Spotify ve uzak Spotify Connect desteklenmez. Ses kaydedilmez, aktarılmaz veya değiştirilmez.

Tanılama günlüğü varsayılan olarak kapalıdır. EXE adlarını, ayarları, ses tepe değerlerini ve medya olaylarını 20 ms hedef aralıkla yerel olarak kaydetmek için gelişmiş ayarlarda açın. En fazla 8 MiB boyutunda iki dosya: Hushify.log ve Hushify.previous.log. GitHub issue'ya gönüllü eklemeden önce günlüğü inceleyin. Ses, parça başlıkları, URL ve tam dosya yolları kaydedilmez.

## Derleme

Windows üzerinde Rust stable: `cargo test --locked` ve `cargo build --locked --release`. [Çeviri kataloğu](../locales/catalog.txt).

## Lisans ve gizlilik

[MIT lisansı](../LICENSE) · [Gizlilik](../PRIVACY.md)
