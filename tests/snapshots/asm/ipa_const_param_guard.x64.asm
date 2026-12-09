
ipa_const_param_guard.x64:	file format elf64-x86-64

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

<patch_map>:
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rcx,2), %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	shlq	$0x2, %rax
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rcx,4), %rcx
               	addq	%rcx, %rax
               	imulq	$0x6, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7, <rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	leaq	(%rcx,%rcx,8), %rcx
               	addq	%rcx, %rax
               	imulq	$0xa, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xb, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xc, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xd, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xe, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xf, <rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	shlq	$0x4, %rax
               	addq	%rcx, %rax
               	imulq	$0x11, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x12, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x13, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x14, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x15, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x16, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x17, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x18, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x19, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x1a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x1b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x1c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x1d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x1e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x1f, <rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	imulq	$0x21, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x22, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x23, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x24, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x25, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x26, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x27, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x28, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x29, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x2a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x2b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x2c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x2d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x2e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x2f, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x30, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x31, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x32, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x33, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x34, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x35, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x36, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x37, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x38, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x39, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x3a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x3b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x3c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x3d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x3e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x3f, <rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	shlq	$0x6, %rax
               	addq	%rcx, %rax
               	imulq	$0x41, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x42, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x43, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x44, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x45, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x46, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x47, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x48, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x49, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x4a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x4b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x4c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x4d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x4e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x4f, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x50, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x51, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x52, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x53, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x54, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x55, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x56, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x57, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x58, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x59, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x5a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x5b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x5c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x5d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x5e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x5f, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x60, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x61, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x62, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x63, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x64, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x65, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x66, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x67, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x68, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x69, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x6a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x6b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x6c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x6d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x6e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x6f, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x70, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x71, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x72, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x73, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x74, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x75, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x76, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x77, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x78, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x79, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x7f, <rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	shlq	$0x7, %rax
               	addq	%rcx, %rax
               	imulq	$0x81, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x82, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x83, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x84, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x85, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x86, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x87, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x88, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x89, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x8a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x8b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x8c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x8d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x8e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x8f, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x90, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x91, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x92, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x93, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x94, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x95, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x96, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x97, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x98, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x99, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x9a, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x9b, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x9c, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x9d, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x9e, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0x9f, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa0, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa1, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa2, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa3, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa4, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa5, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa6, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa7, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa8, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xa9, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xaa, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xab, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xac, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xad, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xae, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xaf, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xb0, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xb1, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xb2, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xb3, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	imulq	$0xb4, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	addq	%rdi, %rax
               	addq	$0x3, %rax
               	retq

<map_a>:
               	movl	$0x3, %esi
               	jmp	<addr>

<map_b>:
               	movl	$0x3, %esi
               	jmp	<addr>

<main>:
               	pushq	%rbx
               	xorl	%edx, %edx
               	movl	$0x5a0, %ecx            # imm = 0x5A0
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm0, (%rdi)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rax,8), %rsi
               	leaq	0x1(%rax), %rdi
               	imulq	%rdi, %rsi
               	addq	%rdx, %rsi
               	movq	0x8(%rcx,%rax,8), %rdx
               	leaq	0x2(%rax), %rdi
               	imulq	%rdi, %rdx
               	addq	%rdx, %rsi
               	movq	0x10(%rcx,%rax,8), %rdx
               	leaq	0x3(%rax), %rdi
               	imulq	%rdi, %rdx
               	addq	%rdx, %rsi
               	movq	0x18(%rcx,%rax,8), %rdx
               	addq	$0x4, %rax
               	imulq	%rax, %rdx
               	addq	%rsi, %rdx
               	cmpl	$0xb4, %eax
               	jl	<addr>
               	leaq	0xa(%rdx), %rbx
               	movl	$0x7, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	%rbx, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	movl	$0x7, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	%rbx, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
