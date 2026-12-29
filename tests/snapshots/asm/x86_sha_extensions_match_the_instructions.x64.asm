
x86_sha_extensions_match_the_instructions.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movabsq	$-0x32e2fdfa50a5fdd5, %rax # imm = 0xCD1D0205AF5A022B
               	movq	%rax, 0x10(%rsp)
               	movabsq	$-0x3de0216ac152a3aa, %rcx # imm = 0xC21FDE953EAD5C56
               	xorl	%eax, %eax
               	movq	%rcx, 0x18(%rsp)
               	movl	$0xdaa9b5f, %edi        # imm = 0xDAA9B5F
               	movl	$0xd665ca49, %ecx       # imm = 0xD665CA49
               	movl	$0xa70480db, %esi       # imm = 0xA70480DB
               	movl	$0xd3dcc5a2, %edx       # imm = 0xD3DCC5A2
               	movq	%rax, %r10
               	movl	%ecx, %r9d
               	andl	%esi, %r9d
               	andnl	%edx, %ecx, %r8d
               	xorl	%r8d, %r9d
               	rorxl	$0x1b, %edi, %r8d
               	addl	%r9d, %r8d
               	addl	0x10(%rsp,%rax,4), %r8d
               	addl	%r10d, %r8d
               	addl	$0x5a827999, %r8d       # imm = 0x5A827999
               	rorl	$0x2, %ecx
               	incq	%rax
               	movq	%rdx, %r10
               	movq	%rsi, %rdx
               	movq	%rcx, %rsi
               	movq	%rdi, %rcx
               	movq	%r8, %rdi
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovd	%edx, %xmm0
               	vpinsrd	$0x1, %esi, %xmm0, %xmm0
               	vpinsrd	$0x2, %ecx, %xmm0, %xmm0
               	vpinsrd	$0x3, %edi, %xmm0, %xmm0
               	vpcmpeqd	<rip>, %xmm0, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movabsq	$-0x32e2fdfa50a5fdd5, %rax # imm = 0xCD1D0205AF5A022B
               	movq	%rax, 0x10(%rsp)
               	movabsq	$-0x3de0216ac152a3aa, %rcx # imm = 0xC21FDE953EAD5C56
               	xorl	%eax, %eax
               	movq	%rcx, 0x18(%rsp)
               	movl	$0xdaa9b5f, %edi        # imm = 0xDAA9B5F
               	movl	$0xd665ca49, %esi       # imm = 0xD665CA49
               	movl	$0xa70480db, %edx       # imm = 0xA70480DB
               	movl	$0xd3dcc5a2, %ecx       # imm = 0xD3DCC5A2
               	movq	%rax, %r10
               	movl	%esi, %r8d
               	xorl	%edx, %r8d
               	xorl	%ecx, %r8d
               	rorxl	$0x1b, %edi, %r11d
               	addl	%r11d, %r8d
               	addl	0x10(%rsp,%rax,4), %r8d
               	addl	%r10d, %r8d
               	addl	$0x6ed9eba1, %r8d       # imm = 0x6ED9EBA1
               	rorl	$0x2, %esi
               	incq	%rax
               	movq	%rcx, %r10
               	movq	%rdx, %rcx
               	movq	%rsi, %rdx
               	movq	%rdi, %rsi
               	movq	%r8, %rdi
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovd	%ecx, %xmm0
               	vpinsrd	$0x1, %edx, %xmm0, %xmm0
               	vpinsrd	$0x2, %esi, %xmm0, %xmm0
               	vpinsrd	$0x3, %edi, %xmm0, %xmm0
               	vpcmpeqd	<rip>, %xmm0, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movabsq	$-0x32e2fdfa50a5fdd5, %rax # imm = 0xCD1D0205AF5A022B
               	movq	%rax, 0x10(%rsp)
               	movabsq	$-0x3de0216ac152a3aa, %rcx # imm = 0xC21FDE953EAD5C56
               	xorl	%eax, %eax
               	movq	%rcx, 0x18(%rsp)
               	movl	$0xdaa9b5f, %edi        # imm = 0xDAA9B5F
               	movl	$0xd665ca49, %esi       # imm = 0xD665CA49
               	movl	$0xa70480db, %edx       # imm = 0xA70480DB
               	movl	$0xd3dcc5a2, %ecx       # imm = 0xD3DCC5A2
               	movq	%rax, %r10
               	movl	%esi, %r8d
               	andl	%edx, %r8d
               	movl	%esi, %r11d
               	andl	%ecx, %r11d
               	xorl	%r11d, %r8d
               	movl	%edx, %r11d
               	andl	%ecx, %r11d
               	xorl	%r11d, %r8d
               	rorxl	$0x1b, %edi, %r11d
               	addl	%r11d, %r8d
               	addl	0x10(%rsp,%rax,4), %r8d
               	addl	%r10d, %r8d
               	addl	$0x8f1bbcdc, %r8d       # imm = 0x8F1BBCDC
               	rorl	$0x2, %esi
               	incq	%rax
               	movq	%rcx, %r10
               	movq	%rdx, %rcx
               	movq	%rsi, %rdx
               	movq	%rdi, %rsi
               	movq	%r8, %rdi
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovd	%ecx, %xmm0
               	vpinsrd	$0x1, %edx, %xmm0, %xmm0
               	vpinsrd	$0x2, %esi, %xmm0, %xmm0
               	vpinsrd	$0x3, %edi, %xmm0, %xmm0
               	vpcmpeqd	<rip>, %xmm0, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movabsq	$-0x32e2fdfa50a5fdd5, %rax # imm = 0xCD1D0205AF5A022B
               	movq	%rax, %cs:0x10(%rsp)
               	movabsq	$-0x3de0216ac152a3aa, %rcx # imm = 0xC21FDE953EAD5C56
               	xorl	%eax, %eax
               	movq	%rcx, 0x18(%rsp)
               	movl	$0xdaa9b5f, %edi        # imm = 0xDAA9B5F
               	movl	$0xd665ca49, %esi       # imm = 0xD665CA49
               	movl	$0xa70480db, %edx       # imm = 0xA70480DB
               	movl	$0xd3dcc5a2, %ecx       # imm = 0xD3DCC5A2
               	movq	%rax, %r10
               	movl	%esi, %r8d
               	xorl	%edx, %r8d
               	xorl	%ecx, %r8d
               	rorxl	$0x1b, %edi, %r11d
               	addl	%r11d, %r8d
               	addl	0x10(%rsp,%rax,4), %r8d
               	addl	%r10d, %r8d
               	addl	$0xca62c1d6, %r8d       # imm = 0xCA62C1D6
               	rorl	$0x2, %esi
               	incq	%rax
               	movq	%rcx, %r10
               	movq	%rdx, %rcx
               	movq	%rsi, %rdx
               	movq	%rdi, %rsi
               	movq	%r8, %rdi
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovd	%ecx, %xmm0
               	vpinsrd	$0x1, %edx, %xmm0, %xmm0
               	vpinsrd	$0x2, %esi, %xmm0, %xmm0
               	vpinsrd	$0x3, %edi, %xmm0, %xmm0
               	vpcmpeqd	<rip>, %xmm0, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
