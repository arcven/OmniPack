// Stop the Shell operation unless its delete callback identifies recycling of the approved item.
#include <windows.h>
#include <shobjidl.h>
#include <shlobj.h>
#include <wrl/client.h>
#include <cwchar>
using Microsoft::WRL::ComPtr;

class RecycleGuard final : public IFileOperationProgressSink {
    LONG refs=1;
    const wchar_t* path;
    BY_HANDLE_FILE_INFORMATION approved{};
public:
    HRESULT completed=E_ABORT;
    RecycleGuard(const wchar_t* p,const BY_HANDLE_FILE_INFORMATION& id):path(p),approved(id){}
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id,void** out) override {
        if(!out)return E_POINTER;*out=nullptr;
        if(id!=IID_IUnknown && id!=IID_IFileOperationProgressSink)return E_NOINTERFACE;
        *out=static_cast<IFileOperationProgressSink*>(this);AddRef();return S_OK;
    }
    ULONG STDMETHODCALLTYPE AddRef() override {return InterlockedIncrement(&refs);}
    ULONG STDMETHODCALLTYPE Release() override {return InterlockedDecrement(&refs);}
    HRESULT STDMETHODCALLTYPE StartOperations() override{return S_OK;}
    HRESULT STDMETHODCALLTYPE FinishOperations(HRESULT) override{return S_OK;}
    HRESULT STDMETHODCALLTYPE PreDeleteItem(DWORD flags,IShellItem* item) override{
        if(!(flags&TSF_DELETE_RECYCLE_IF_POSSIBLE))return E_ABORT;
        PWSTR name=nullptr;HRESULT hr=item->GetDisplayName(SIGDN_FILESYSPATH,&name);
        if(FAILED(hr))return hr;
        bool same=std::wcscmp(name,path)==0;CoTaskMemFree(name);
        if(!same)return E_ABORT;
        HANDLE f=CreateFileW(path,FILE_READ_ATTRIBUTES,FILE_SHARE_READ|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr);
        if(f==INVALID_HANDLE_VALUE)return HRESULT_FROM_WIN32(GetLastError());
        BY_HANDLE_FILE_INFORMATION now{};same=GetFileInformationByHandle(f,&now) &&
            now.dwVolumeSerialNumber==approved.dwVolumeSerialNumber && now.nFileIndexHigh==approved.nFileIndexHigh &&
            now.nFileIndexLow==approved.nFileIndexLow && now.nNumberOfLinks==1 && now.dwFileAttributes==approved.dwFileAttributes;
        CloseHandle(f);return same?S_OK:E_ABORT;
    }
    HRESULT STDMETHODCALLTYPE PostDeleteItem(DWORD,IShellItem*,HRESULT hr,IShellItem*) override{completed=hr;return S_OK;}
    HRESULT STDMETHODCALLTYPE PreRenameItem(DWORD,IShellItem*,LPCWSTR) override{return E_ABORT;}
    HRESULT STDMETHODCALLTYPE PostRenameItem(DWORD,IShellItem*,LPCWSTR,HRESULT,IShellItem*) override{return S_OK;}
    HRESULT STDMETHODCALLTYPE PreMoveItem(DWORD,IShellItem*,IShellItem*,LPCWSTR) override{return E_ABORT;}
    HRESULT STDMETHODCALLTYPE PostMoveItem(DWORD,IShellItem*,IShellItem*,LPCWSTR,HRESULT,IShellItem*) override{return S_OK;}
    HRESULT STDMETHODCALLTYPE PreCopyItem(DWORD,IShellItem*,IShellItem*,LPCWSTR) override{return E_ABORT;}
    HRESULT STDMETHODCALLTYPE PostCopyItem(DWORD,IShellItem*,IShellItem*,LPCWSTR,HRESULT,IShellItem*) override{return S_OK;}
    HRESULT STDMETHODCALLTYPE PreNewItem(DWORD,IShellItem*,LPCWSTR) override{return E_ABORT;}
    HRESULT STDMETHODCALLTYPE PostNewItem(DWORD,IShellItem*,LPCWSTR,LPCWSTR,DWORD,HRESULT,IShellItem*) override{return S_OK;}
    HRESULT STDMETHODCALLTYPE UpdateProgress(UINT,UINT) override{return S_OK;}
    HRESULT STDMETHODCALLTYPE ResetTimer() override{return S_OK;}
    HRESULT STDMETHODCALLTYPE PauseTimer() override{return S_OK;}
    HRESULT STDMETHODCALLTYPE ResumeTimer() override{return S_OK;}
};
static HRESULT recycle(const wchar_t* path,HANDLE source){
    BY_HANDLE_FILE_INFORMATION info{};if(!GetFileInformationByHandle(source,&info))return HRESULT_FROM_WIN32(GetLastError());
    RecycleGuard guard(path,info);ComPtr<IFileOperation> op;ComPtr<IShellItem> item;
    HRESULT hr=CoCreateInstance(CLSID_FileOperation,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&op));
    if(SUCCEEDED(hr))hr=op->SetOperationFlags(FOFX_RECYCLEONDELETE|FOFX_EARLYFAILURE|FOF_NOERRORUI|FOF_SILENT|FOF_NOCONFIRMATION);
    if(SUCCEEDED(hr))hr=SHCreateItemFromParsingName(path,nullptr,IID_PPV_ARGS(&item));
    if(SUCCEEDED(hr))hr=op->DeleteItem(item.Get(),&guard);
    if(SUCCEEDED(hr))hr=op->PerformOperations();
    BOOL aborted=TRUE;if(SUCCEEDED(hr))hr=op->GetAnyOperationsAborted(&aborted);
    return FAILED(hr)?hr:(aborted?E_ABORT:guard.completed);
}
extern "C" HRESULT omni_recycle(const wchar_t* path,HANDLE source){
    HRESULT hr=CoInitializeEx(nullptr,COINIT_APARTMENTTHREADED);
    if(FAILED(hr))return hr;
    hr=recycle(path,source);CoUninitialize();return hr;
}
