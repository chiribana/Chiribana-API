// Single boot diagnostic. No hooks, process enumeration, provider calls or IPC.
#include <fcntl.h>
#include <unistd.h>
#include "zygisk.hpp"

namespace {
class Observer final : public zygisk::ModuleBase {
    zygisk::Api *api_ = nullptr;
public:
    void onLoad(zygisk::Api *api, JNIEnv *) override { api_ = api; }

    void preAppSpecialize(zygisk::AppSpecializeArgs *) override {
        api_->setOption(zygisk::DLCLOSE_MODULE_LIBRARY);
    }

    void preServerSpecialize(zygisk::ServerSpecializeArgs *) override {
        api_->setOption(zygisk::DLCLOSE_MODULE_LIBRARY);
        const int fd = open("/proc/sys/kernel/random/boot_id", O_RDONLY | O_CLOEXEC);
        if (fd < 0) return;
        char id[36];
        const ssize_t len = read(fd, id, sizeof(id));
        close(fd);
        if (len != sizeof(id)) return;
        const int dir = api_->getModuleDir();
        if (dir < 0) return;
        // Never follow a link or truncate an existing inode. Missing evidence is unknown.
        const char *name = ".zygisk-server-boot";
        unlinkat(dir, name, 0);
        const int marker = openat(dir, name, O_WRONLY | O_CLOEXEC | O_CREAT | O_EXCL | O_NOFOLLOW, 0600);
        if (marker >= 0) {
            if (write(marker, id, sizeof(id)) != sizeof(id)) unlinkat(dir, name, 0);
            close(marker);
        }
        close(dir);
    }
};
}
REGISTER_ZYGISK_MODULE(Observer)
