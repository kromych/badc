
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
               	movl	$0x40, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edx
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edx
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpaddq	%ymm0, %ymm1, %ymm1
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x4, %rax
               	nopw	(%rax,%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %r10
               	leaq	(%rsp), %rcx
               	xorl	%edx, %edx
               	movq	%rdx, %rax
               	movq	%rax, %rdi
               	shlq	$0x7, %rdi
               	leaq	(%rcx,%rdi), %r8
               	movq	%rax, %rsi
               	shlq	$0x4, %rsi
               	movq	%rsi, (%r8)
               	addq	%rsi, %rdx
               	incq	%rsi
               	movq	%rsi, 0x8(%r8)
               	leaq	(%rcx,%rdi), %rsi
               	movq	0x8(%rsi), %rsi
               	leaq	(%rdx,%rsi), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0x2(%rdi), %r8
               	movq	%r8, 0x10(%rsi)
               	addq	%r9, %r8
               	addq	$0x3, %rdi
               	movq	%rdi, 0x18(%rsi)
               	addq	%rcx, %rdx
               	movq	0x18(%rdx), %rdx
               	leaq	(%r8,%rdx), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0x4(%rdi), %r8
               	movq	%r8, 0x20(%rsi)
               	addq	%r9, %r8
               	addq	$0x5, %rdi
               	movq	%rdi, 0x28(%rsi)
               	addq	%rcx, %rdx
               	movq	0x28(%rdx), %rdx
               	leaq	(%r8,%rdx), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0x6(%rdi), %r8
               	movq	%r8, 0x30(%rsi)
               	addq	%r9, %r8
               	addq	$0x7, %rdi
               	movq	%rdi, 0x38(%rsi)
               	addq	%rcx, %rdx
               	movq	0x38(%rdx), %rdx
               	leaq	(%r8,%rdx), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0x8(%rdi), %r8
               	movq	%r8, 0x40(%rsi)
               	addq	%r9, %r8
               	addq	$0x9, %rdi
               	movq	%rdi, 0x48(%rsi)
               	addq	%rcx, %rdx
               	movq	0x48(%rdx), %rdx
               	leaq	(%r8,%rdx), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0xa(%rdi), %r8
               	movq	%r8, 0x50(%rsi)
               	addq	%r9, %r8
               	addq	$0xb, %rdi
               	movq	%rdi, 0x58(%rsi)
               	addq	%rcx, %rdx
               	movq	0x58(%rdx), %rdx
               	leaq	(%r8,%rdx), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0xc(%rdi), %r8
               	movq	%r8, 0x60(%rsi)
               	addq	%r9, %r8
               	addq	$0xd, %rdi
               	movq	%rdi, 0x68(%rsi)
               	addq	%rcx, %rdx
               	movq	0x68(%rdx), %rdx
               	leaq	(%r8,%rdx), %r9
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	leaq	(%rcx,%rdx), %rsi
               	movq	%rax, %rdi
               	shlq	$0x4, %rdi
               	leaq	0xe(%rdi), %r8
               	movq	%r8, 0x70(%rsi)
               	addq	%r9, %r8
               	addq	$0xf, %rdi
               	movq	%rdi, 0x78(%rsi)
               	addq	%rcx, %rdx
               	movq	0x78(%rdx), %rdx
               	addq	%r8, %rdx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	cmpq	%r10, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	vzeroupper
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	cmpq	$0x0, (%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	vzeroupper
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	movq	0x1f8(%rsp), %rax
               	cmpq	$0x3f, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	vzeroupper
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	movq	0xb8(%rsp), %rax
               	cmpq	$0x17, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	vzeroupper
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
               	xorl	%eax, %eax
               	vzeroupper
               	addq	$0x208, %rsp            # imm = 0x208
               	retq
