
vla_array_type.x64:	file format elf64-x86-64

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

<one_dim>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x10, %rsp
               	movslq	%edi, %rdi
               	movq	%rdi, %r9
               	shlq	$0x2, %r9
               	movq	%r9, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rsi
               	subq	%r11, %rsi
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rsi, %rsp
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %r8       # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r8       # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r8       # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmulld	<rip>, %ymm0, %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	%ymm1, (%r8)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	imull	$0xa, %eax, %ecx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdi, %rax
               	shlq	$0x2, %rax
               	cmpq	%rax, %r9
               	jne	<addr>
               	cmpl	$0xa, 0x4(%rsi)
               	jne	<addr>
               	cmpl	$0x14, 0x8(%rsi)
               	je	<addr>
               	movl	$0x2, %eax
               	leave
               	retq
               	leaq	(%rsi,%r9), %rcx
               	movq	%rcx, %rax
               	subq	%rsi, %rax
               	cmpq	%r9, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	leave
               	retq
               	cqto
               	idivq	%r9
               	cmpq	$0x1, %rax
               	jne	<addr>
               	cmpl	$0x1e, 0xc(%rsi)
               	jne	<addr>
               	subq	%r9, %rcx
               	cmpq	%rsi, %rcx
               	je	<addr>
               	movl	$0x7, %eax
               	leave
               	retq
               	movq	%r9, %rdx
               	shlq	%rdx
               	leaq	(%rcx,%rdx), %rax
               	subq	%rdx, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	leaq	0x4(%rax), %rcx
               	leaq	0x4(%rsi), %rdx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	leal	-0x1(%rdi), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rax,%rcx,4), %eax
               	imull	$0xa, %ecx, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	leave
               	retq
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x8, %eax
               	leave
               	retq
               	movl	$0x5, %eax
               	leave
               	retq
               	movl	$0x4, %eax
               	leave
               	retq
               	movl	$0x1, %eax
               	leave
               	retq

<two_dim>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	imulq	$0xc, %rdi, %rbx
               	movq	%rbx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r9
               	subq	%r11, %r9
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r9, %rsp
               	imulq	$0xc, %rdi, %rax
               	movq	%rax, -0x18(%rbp)
               	movq	%rax, %r8
               	addq	$0xf, %r8
               	andq	$-0x10, %r8
               	movq	%rsp, %r10
               	subq	%r8, %r10
               	shrq	$0xc, %r8
               	testq	%r8, %r8
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r8
               	jne	<addr>
               	movq	%r10, %rsp
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	imulq	$0xc, %rax, %rsi
               	leaq	(%r9,%rsi), %rdx
               	leal	(%rax,%rax,2), %ecx
               	movl	%ecx, (%rdx)
               	addq	%r10, %rsi
               	leal	0x64(%rcx), %r8d
               	movl	%r8d, (%rsi)
               	leal	0x1(%rcx), %r11d
               	movl	%r11d, 0x4(%rdx)
               	leal	0x1(%r8), %r11d
               	movl	%r11d, 0x4(%rsi)
               	addl	$0x2, %ecx
               	movl	%ecx, 0x8(%rdx)
               	leal	0x2(%r8), %ecx
               	movl	%ecx, 0x8(%rsi)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	leal	(%rdi,%rdi,2), %eax
               	movslq	%eax, %rax
               	shlq	$0x2, %rax
               	cmpq	%rax, %rbx
               	jne	<addr>
               	movq	-0x18(%rbp), %rax
               	cmpq	%rbx, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	cmpl	$0x5, 0x14(%r9)
               	jne	<addr>
               	cmpl	$0x69, 0x14(%r10)
               	je	<addr>
               	movl	$0xc, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	leaq	0x14(%r9), %rax
               	subq	%r9, %rax
               	cmpq	$0x14, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	leal	-0x1(%rdi), %eax
               	movslq	%eax, %rax
               	imulq	$0xc, %rax, %rcx
               	leaq	(%r9,%rcx), %rdx
               	movl	(%rdx), %edx
               	leal	(%rax,%rax,2), %eax
               	cmpl	%eax, %edx
               	je	<addr>
               	movl	$0xf, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	leaq	0xc(%r9), %rdx
               	subq	%r9, %rdx
               	cmpq	$0xc, %rdx
               	je	<addr>
               	movl	$0x10, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	addq	%r10, %rcx
               	movl	0x8(%rcx), %ecx
               	addl	$0x66, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movq	%rdi, %rdx
               	shlq	$0x3, %rdx
               	movq	%rdx, %r9
               	addq	$0xf, %r9
               	andq	$-0x10, %r9
               	movq	%rsp, %rcx
               	subq	%r9, %rcx
               	shrq	$0xc, %r9
               	testq	%r9, %r9
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r9
               	jne	<addr>
               	movq	%rcx, %rsp
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	imulq	$0xc, %rax, %rsi
               	addq	%r10, %rsi
               	movq	%rsi, (%rcx,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rdi, %rax
               	shlq	$0x3, %rax
               	cmpq	%rax, %rdx
               	jne	<addr>
               	leal	-0x1(%rdi), %eax
               	movslq	%eax, %rax
               	movq	(%rcx,%rax,8), %rcx
               	movl	0x8(%rcx), %ecx
               	leal	(%rax,%rax,2), %eax
               	addl	$0x66, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x12, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	xorl	%eax, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x11, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq

<main>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	leal	0x4(%rbx), %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	retq
               	leal	0x2(%rbx), %edi
               	popq	%rbx
               	jmp	<addr>
