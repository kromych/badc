
typedef_array_outer_dim.x64:	file format elf64-x86-64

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
               	subq	$0x208, %rsp            # imm = 0x208
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %ecx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %ecx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %ecx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpaddq	%ymm0, %ymm1, %ymm1
               	vpaddq	<rip>, %ymm0, %ymm0
               	addq	$0x4, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vzeroupper
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %r9
               	leaq	(%rsp), %rdi
               	xorl	%esi, %esi
               	movq	%rsi, %rdx
               	movq	%rdx, %rax
               	shlq	$0x7, %rax
               	leaq	(%rdi,%rax), %rcx
               	movq	%rdx, %rax
               	shlq	$0x4, %rax
               	movq	%rax, (%rcx)
               	leaq	(%rsi,%rax), %r8
               	leaq	0x1(%rax), %rsi
               	movq	%rsi, 0x8(%rcx)
               	addq	%rsi, %r8
               	leaq	0x2(%rax), %rsi
               	movq	%rsi, 0x10(%rcx)
               	addq	%rsi, %r8
               	leaq	0x3(%rax), %rsi
               	movq	%rsi, 0x18(%rcx)
               	addq	%rsi, %r8
               	leaq	0x4(%rax), %rsi
               	movq	%rsi, 0x20(%rcx)
               	addq	%rsi, %r8
               	leaq	0x5(%rax), %rsi
               	movq	%rsi, 0x28(%rcx)
               	addq	%rsi, %r8
               	leaq	0x6(%rax), %rsi
               	movq	%rsi, 0x30(%rcx)
               	addq	%rsi, %r8
               	leaq	0x7(%rax), %rsi
               	movq	%rsi, 0x38(%rcx)
               	addq	%rsi, %r8
               	leaq	0x8(%rax), %rsi
               	movq	%rsi, 0x40(%rcx)
               	addq	%rsi, %r8
               	leaq	0x9(%rax), %rsi
               	movq	%rsi, 0x48(%rcx)
               	addq	%rsi, %r8
               	leaq	0xa(%rax), %rsi
               	movq	%rsi, 0x50(%rcx)
               	addq	%rsi, %r8
               	leaq	0xb(%rax), %rsi
               	movq	%rsi, 0x58(%rcx)
               	addq	%rsi, %r8
               	leaq	0xc(%rax), %rsi
               	movq	%rsi, 0x60(%rcx)
               	addq	%rsi, %r8
               	leaq	0xd(%rax), %rsi
               	movq	%rsi, 0x68(%rcx)
               	addq	%rsi, %r8
               	leaq	0xe(%rax), %rsi
               	movq	%rsi, 0x70(%rcx)
               	addq	%r8, %rsi
               	addq	$0xf, %rax
               	movq	%rax, 0x78(%rcx)
               	addq	%rax, %rsi
               	incq	%rdx
               	cmpl	$0x4, %edx
               	jl	<addr>
               	cmpq	%r9, %rsi
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	cmpq	$0x0, (%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	cmpq	$0x3f, 0x1f8(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	cmpq	$0x17, 0xb8(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	xorl	%eax, %eax
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
