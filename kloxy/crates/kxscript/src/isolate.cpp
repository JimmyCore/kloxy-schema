// Start suspended with no capabilities, then bind the process to a single-process job.
#define _WIN32_WINNT 0x0A00
#include <winsock2.h>
#include <windows.h>
#include <userenv.h>

extern "C" int kx_single_input(HANDLE file, const wchar_t* expected) {
    BY_HANDLE_FILE_INFORMATION info{};
    if (GetFileType(file) != FILE_TYPE_DISK || !GetFileInformationByHandle(file, &info) ||
        info.nNumberOfLinks != 1 || (info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)))
        return 0;
    wchar_t path[32768];
    DWORD count = GetFinalPathNameByHandleW(file, path, 32768, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS);
    return count && count < 32768 && wcscmp(path, expected) == 0;
}

struct Owned {
    HANDLE h = nullptr;
    ~Owned() { if (h) CloseHandle(h); }
};
struct Sid {
    PSID p = nullptr;
    ~Sid() { if (p) FreeSid(p); }
};
struct Attributes {
    LPPROC_THREAD_ATTRIBUTE_LIST list;
    ~Attributes() { DeleteProcThreadAttributeList(list); }
};

extern "C" DWORD kx_start(const wchar_t* image, HANDLE input, HANDLE output, HANDLE* owner, HANDLE* process) {
    Owned job{CreateJobObjectW(nullptr, nullptr)};
    if (!job.h) return GetLastError();
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limit{};
    limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE |
        JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
    limit.BasicLimitInformation.ActiveProcessLimit = 1;
    limit.ProcessMemoryLimit = 512ULL << 20;
    if (!SetInformationJobObject(job.h, JobObjectExtendedLimitInformation, &limit, sizeof(limit))) return GetLastError();
    Sid sid;
    const wchar_t* name=L"Kloxy.Script.NoCapabilities";
    HRESULT hr = CreateAppContainerProfile(name,name,name,nullptr,0,&sid.p);
    if (hr==HRESULT_FROM_WIN32(ERROR_ALREADY_EXISTS)) hr=DeriveAppContainerSidFromAppContainerName(name,&sid.p);
    if (FAILED(hr)) return hr;
    SECURITY_CAPABILITIES caps{};
    caps.AppContainerSid = sid.p;
    HANDLE self = GetCurrentProcess();
    Owned in, out;
    if (!DuplicateHandle(self,input,self,&in.h,0,TRUE,DUPLICATE_SAME_ACCESS) ||
        !DuplicateHandle(self,output,self,&out.h,0,TRUE,DUPLICATE_SAME_ACCESS)) return GetLastError();
    HANDLE handles[] = {in.h,out.h};
    SIZE_T bytes = 0;
    InitializeProcThreadAttributeList(nullptr,3,0,&bytes);
    alignas(void*) BYTE storage[4096];
    if (!bytes || bytes > sizeof(storage)) return ERROR_INSUFFICIENT_BUFFER;
    auto list = reinterpret_cast<LPPROC_THREAD_ATTRIBUTE_LIST>(storage);
    if (!InitializeProcThreadAttributeList(list,3,0,&bytes)) return GetLastError();
    Attributes guard{list};
    DWORD policy = PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT;
    if (!UpdateProcThreadAttribute(list,0,PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,&caps,sizeof(caps),nullptr,nullptr) ||
        !UpdateProcThreadAttribute(list,0,PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY,&policy,sizeof(policy),nullptr,nullptr) ||
        !UpdateProcThreadAttribute(list,0,PROC_THREAD_ATTRIBUTE_HANDLE_LIST,handles,sizeof(handles),nullptr,nullptr)) return GetLastError();
    STARTUPINFOEXW start{};
    start.StartupInfo.cb=sizeof(start);
    start.StartupInfo.dwFlags=STARTF_USESTDHANDLES;
    start.StartupInfo.hStdInput=in.h;
    start.StartupInfo.hStdOutput=out.h;
    start.StartupInfo.hStdError=out.h;
    start.lpAttributeList=list;
    PROCESS_INFORMATION pi{};
    wchar_t env[2048]{};
    DWORD pos=0;
    const wchar_t* names[]={L"SystemRoot",L"LOCALAPPDATA"};
    for(auto var:names){
        DWORD length=lstrlenW(var);
        if (pos+length+3>=2048) return ERROR_BUFFER_OVERFLOW;
        lstrcpyW(env+pos,var);
        pos+=length;
        env[pos++]='=';
        DWORD len=GetEnvironmentVariableW(var,env+pos,2047-pos);
        if (!len || len>=2047-pos) return ERROR_BUFFER_OVERFLOW;
        pos+=len+1;
    }
    wchar_t cmd[] = L"kloxy-worker --kloxy-script-worker";
    wchar_t system[MAX_PATH];
    UINT n=GetSystemDirectoryW(system,MAX_PATH);
    if (!n || n>=MAX_PATH) return ERROR_BAD_PATHNAME;
    if (!CreateProcessW(image,cmd,nullptr,nullptr,TRUE,EXTENDED_STARTUPINFO_PRESENT|CREATE_SUSPENDED|
        CREATE_NO_WINDOW|CREATE_UNICODE_ENVIRONMENT,env,system,&start.StartupInfo,&pi)) return GetLastError();
    Owned thread{pi.hThread};
    Owned child{pi.hProcess};
    Owned token;
    DWORD container=0, size=0;
    if (!OpenProcessToken(child.h,TOKEN_QUERY,&token.h) ||
        !GetTokenInformation(token.h,TokenIsAppContainer,&container,sizeof(container),&size) ||
        !container || !AssignProcessToJobObject(job.h,child.h) || ResumeThread(thread.h)!=1) {
        TerminateProcess(child.h,1);
        return ERROR_ACCESS_DENIED;
    }
    *owner=job.h;
    *process=child.h;
    child.h=job.h=nullptr;
    return ERROR_SUCCESS;
}

extern "C" BOOL kx_restricted() {
    Owned token;
    DWORD container=0, size=0;
    BOOL job=FALSE;
    return OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&token.h) &&
        GetTokenInformation(token.h,TokenIsAppContainer,&container,sizeof(container),&size) &&
        container && IsProcessInJob(GetCurrentProcess(),nullptr,&job) && job;
}

extern "C" BOOL kx_completed(HANDLE process) {
    DWORD code=1;
    return WaitForSingleObject(process,2000)==WAIT_OBJECT_0 && GetExitCodeProcess(process,&code) && !code;
}

extern "C" BOOL kx_network_denied(unsigned short port) {
    WSADATA data{};
    if (WSAStartup(MAKEWORD(2,2),&data)!=0) return TRUE;
    SOCKET s=socket(AF_INET,SOCK_STREAM,IPPROTO_TCP);
    sockaddr_in address{};
    address.sin_family=AF_INET;
    address.sin_addr.s_addr=htonl(INADDR_LOOPBACK);
    address.sin_port=htons(port);
    BOOL denied=s==INVALID_SOCKET || connect(s,reinterpret_cast<sockaddr*>(&address),sizeof(address))==SOCKET_ERROR;
    if (s!=INVALID_SOCKET) closesocket(s);
    WSACleanup();
    return denied;
}
