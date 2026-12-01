
unroll_multi_exit_peel_guard.x64:	file format elf64-x86-64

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

<tier_idx>:
               	movl	$0x3, %eax
               	retq

<tier_span>:
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	movq	%rcx, %rax
               	movq	(%rdx,%rcx,8), %rsi
               	addq	%rsi, %rax
               	incq	%rcx
               	cmpl	$0x3, %ecx
               	jle	<addr>
               	imulq	%rdi, %rax
               	retq

<walk>:
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	imulq	%rdi, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	addq	%rcx, %rax
               	retq
               	movl	$0x1, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	$0xa, %rdx, %rdx
               	imulq	%rdi, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movl	$0x2, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x64, %rdx, %rdx
               	imulq	%rdi, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	imulq	%rdi, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>

<scan>:
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	xorq	$-0x1, %rax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpq	%rdi, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	imulq	$0xa, %rax, %rax
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rdi, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rdi, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rdi, %rax
               	jmp	<addr>

<main>:
               	subq	$0x18, %rsp
               	movl	$0x2, %ecx
               	movq	$0x1, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	addq	%rsi, %rdx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x64, %rsi, %rsi
               	addq	%rsi, %rdx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	leaq	(%rdx,%rcx), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%r9,%rax,8), %rdx
               	movl	$0x3, %esi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rsi
               	movq	(%r8,%rsi,8), %rsi
               	imulq	%rsi, %rdx
               	addq	%rdx, %rcx
               	movq	(%r10,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %r10
               	movq	%r10, 0x8(%rsp)
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rdx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%r9,%rax,8), %rcx
               	movl	$0x3, %esi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rsi
               	movq	(%r8,%rsi,8), %rsi
               	imulq	%rsi, %rcx
               	shlq	%rcx
               	addq	%rcx, %rdx
               	movq	(%r10,%rax,8), %rcx
               	nopl	(%rax)
               	testq	%rcx, %rcx
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rdx, %rax
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movl	$0x3, %esi
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	imulq	%rsi, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	leaq	(%rax,%rcx), %r11
               	movl	<rip>, %r10d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%r10d, %eax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rax,8), %rcx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %r8d
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %r8
               	movq	(%rdi,%r8,8), %rdi
               	imulq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	addq	%rcx, %rdx
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx,%rax,8), %rcx
               	testq	%rcx, %rcx
               	jl	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	%r10d, %eax
               	jl	<addr>
               	addq	%rdx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movq	$-0x2, %r8
               	xorl	%eax, %eax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	xorq	$-0x1, %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rcx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	cmpq	%r8, %rsi
               	jl	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	%r9d, %eax
               	jl	<addr>
               	cmpq	%rcx, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x1, %rsi
               	xorl	%eax, %eax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	xorq	$-0x1, %rdx
               	movl	<rip>, %r9d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rax,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rcx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	cmpq	%rsi, %rdi
               	jl	<addr>
               	incq	%rax
               	nop
               	cmpl	%r9d, %eax
               	jl	<addr>
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	xorq	$-0x1, %rdx
               	movl	<rip>, %r8d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%r8d, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rcx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rax
               	cmpl	%r8d, %eax
               	jl	<addr>
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	xorq	$-0x1, %rcx
               	movl	<rip>, %r8d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%r8d, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	nopw	(%rax,%rax)
               	cmpq	$0x1, %rsi
               	jl	<addr>
               	incq	%rax
               	cmpl	%r8d, %eax
               	jl	<addr>
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	xorq	$-0x1, %rcx
               	movl	<rip>, %r8d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%r8d, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rax,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	cmpq	$0x2, %rsi
               	jl	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %eax
               	jl	<addr>
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rcx
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rcx
               	leaq	0x2(%rcx), %r10
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3, %edi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rdi
               	movq	(%rsi,%rdi,8), %rsi
               	imulq	%rsi, %rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	nopl	(%rax,%rax)
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %r10
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %r10
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3, %edi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rdi
               	movq	(%rsi,%rdi,8), %rsi
               	imulq	%rsi, %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %r10
               	jne	<addr>
               	movl	$0x3, %ecx
               	xorl	%edx, %edx
               	movq	<rip>, %rax # <addr>
               	imulq	%rcx, %rax
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	leaq	(%rax,%rdx), %r11
               	movl	<rip>, %r10d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%r10d, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %r8d
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %r8
               	movq	(%rdi,%r8,8), %rdi
               	imulq	%rdi, %rsi
               	imulq	%rcx, %rsi
               	addq	%rsi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	%r10d, %eax
               	jl	<addr>
               	addq	%rdx, %rax
               	cmpq	%rax, %r11
               	jne	<addr>
               	movq	$-0x2, %rsi
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	cmpq	%rsi, %rdi
               	jl	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x1, %rsi
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r9d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	imulq	%rdi, %r8
               	addq	%r8, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	cmpq	%rsi, %rdi
               	jl	<addr>
               	incq	%rcx
               	nop
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r8d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r8d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	nopw	(%rax,%rax)
               	cmpq	$0x1, %rsi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r8d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	cmpq	$0x2, %rsi
               	jl	<addr>
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r8d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	nopl	(%rax)
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %r10
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3, %edi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rdi
               	movq	(%rsi,%rdi,8), %rsi
               	imulq	%rsi, %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %r10
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	movl	<rip>, %r8d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi,%rcx,8), %rdi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsi,%rcx,8), %rsi
               	nopl	(%rax,%rax)
               	testq	%rsi, %rsi
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %r10
               	movl	<rip>, %r9d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3, %edi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rdi
               	movq	(%rsi,%rdi,8), %rsi
               	imulq	%rsi, %rdx
               	addq	%rdx, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rdx
               	nop
               	testq	%rdx, %rdx
               	jl	<addr>
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %r10
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %eax
               	movq	$0x1, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rdx # <addr>
               	shlq	%rdx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	shlq	%rsi
               	addq	%rdx, %rsi
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x64, %rdx, %rdx
               	shlq	%rdx
               	addq	%rsi, %rdx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jge	<addr>
               	addq	%rdx, %rax
               	cmpq	$0x21c6, %rax           # imm = 0x21C6
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	$-0x2, %rdx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	xorq	$-0x1, %rax
               	cmpq	$0x10e1, %rax           # imm = 0x10E1
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rcx
               	movq	(%rdx,%rax,8), %rsi
               	addq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x3, %eax
               	jle	<addr>
               	shlq	%rcx
               	cmpq	$0x8ae, %rcx            # imm = 0x8AE
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rdx, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	imulq	$0xa, %rcx, %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rdx, %rcx
               	jmp	<addr>
               	movl	$0x3, %eax
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x3e8, %rsi, %rsi      # imm = 0x3E8
               	shlq	%rsi
               	addq	%rsi, %rdx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x1, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x2, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x64, %rsi, %rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x3e8, %rsi, %rsi      # imm = 0x3E8
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jmp	<addr>
               	movl	$0x1, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x2, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x64, %rsi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x3e8, %rsi, %rsi      # imm = 0x3E8
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x2, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	imulq	$0xa, %rcx, %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x2, %rcx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x1, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	imulq	$0xa, %rcx, %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x1, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x1, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x1, %rcx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	imulq	$0xa, %rcx, %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	imulq	$0xa, %rcx, %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rsi, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rsi, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rsi, %rcx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	imulq	$0xa, %rcx, %rcx
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rsi, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rsi, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rsi, %rcx
               	jmp	<addr>
               	movl	$0x1, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	imulq	%rcx, %rsi
               	addq	%rsi, %rax
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x2, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x64, %rsi, %rsi
               	imulq	%rcx, %rsi
               	addq	%rsi, %rax
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	imulq	%rcx, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x1, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x2, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x64, %rsi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x3e8, %rsi, %rsi      # imm = 0x3E8
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	imulq	$0xa, %rax, %rax
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x2, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x2, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2, %rax
               	jmp	<addr>
               	xorq	$-0x1, %rdx
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x1, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	imulq	$0xa, %rax, %rax
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x1, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	$0x1, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	addq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x1, %rax
               	jmp	<addr>
               	xorq	$-0x1, %rcx
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	imulq	$0xa, %rax, %rax
               	addq	%rdx, %rax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	leaq	(%rax,%rcx), %rdx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jmp	<addr>
               	xorq	$-0x1, %rcx
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rsi, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	imulq	$0xa, %rax, %rax
               	addq	%rdx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rsi, %rcx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rsi, %rcx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	leaq	(%rax,%rcx), %rdx
               	movq	<rip>, %rax # <addr>
               	cmpq	%rsi, %rax
               	jmp	<addr>
               	xorq	$-0x1, %rcx
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%r8, %rax
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	imulq	$0xa, %rax, %rax
               	addq	%rdx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%r8, %rcx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%r8, %rcx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	leaq	(%rax,%rcx), %rdx
               	movq	<rip>, %rax # <addr>
               	cmpq	%r8, %rax
               	jmp	<addr>
               	movl	$0x1, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	$0xa, %rdx, %rdx
               	imulq	%rsi, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movl	$0x2, %ecx
               	movq	<rip>, %rdx # <addr>
               	imulq	$0x64, %rdx, %rdx
               	imulq	%rsi, %rdx
               	addq	%rdx, %rax
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	movq	<rip>, %rcx # <addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	imulq	%rsi, %rcx
               	addq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
               	movl	$0x1, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0xa, %rsi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x2, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x64, %rsi, %rsi
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x3, %edx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x3e8, %rsi, %rsi      # imm = 0x3E8
               	shlq	%rsi
               	addq	%rsi, %rcx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rsi # <addr>
               	imulq	$0x3e8, %rsi, %rsi      # imm = 0x3E8
               	addq	%rsi, %rdx
               	movq	<rip>, %rsi # <addr>
               	testq	%rsi, %rsi
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
