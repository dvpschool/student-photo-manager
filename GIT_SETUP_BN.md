# Git Bash দিয়ে প্রজেক্ট শুরু করার ধাপ (বাংলা)

## ১. zip আনজিপ করুন
`student-photo-manager.zip` আনজিপ করে আপনার প্রজেক্ট ফোল্ডারে রাখুন, যেমন:
`C:\Users\<আপনার নাম>\Desktop\Projects\student-photo-manager`

## ২. VS Code-এ খুলুন
VS Code খুলুন → File → Open Folder → `student-photo-manager` সিলেক্ট করুন।
Extensions পপআপে "Install" চাপুন (rust-analyzer সহ)।

## ৩. VS Code-এ Git Bash টার্মিনাল
Terminal → New Terminal → ড্রপডাউন থেকে **Git Bash** সিলেক্ট করুন।
(না দেখলে: ড্রপডাউন → Select Default Profile → Git Bash)

## ৪. Git সেটআপ (প্রথমবার শুধু একবার)
```bash
git config --global user.name "আপনার নাম"
git config --global user.email "you@example.com"
```

## ৫. Git রিপোজিটরি শুরু করুন
```bash
cd /c/Users/<আপনার নাম>/Desktop/Projects/student-photo-manager
git init
git add .
git commit -m "Phase 2: foundation window and settings"
```

## ৬. Rust ঠিক আছে কি না যাচাই
```bash
rustc --version
cargo --version
```

## ৭. কোড যাচাই ও চালানো
```bash
cargo check
cargo test
cargo run
```

## ৮. প্রতিটি ফেজের পর কমিট
```bash
git add .
git commit -m "Phase X: বিবরণ"
```

## ৯. দরকারী কমান্ড
```bash
git status        # কী পরিবর্তন হয়েছে
git log --oneline # কমিট ইতিহাস
git diff          # পরিবর্তনের বিস্তারিত
```

## সমস্যা হলে
- `cargo: command not found` → টার্মিনাল বন্ধ করে নতুন Git Bash খুলুন (PATH আপডেট হতে হয়)।
- MSVC linker error → Visual Studio Build Tools-এ "Desktop development with C++" আছে কি না দেখুন।
- `.gitignore` ফাইল `target/` ও `output/` বাদ দেয়, তাই এগুলো GitHub-এ যাবে না, এটা স্বাভাবিক।
