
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
               	imulq	$0x457, %rdi, %rax      # imm = 0x457
               	retq

<walk>:
               	xorl	%ecx, %ecx
               	movq	%rdi, %rax
               	imulq	<rip>, %rax # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	addq	%rcx, %rax
               	retq
               	movl	$0x1, %ecx
               	imulq	$0xa, <rip>, %rdx # <addr>
               	imulq	%rdi, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %ecx
               	imulq	$0x64, <rip>, %rdx # <addr>
               	imulq	%rdi, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %ecx
               	imulq	$0x3e8, <rip>, %rdx # imm = 0x3E8
                                                # <addr>
               	imulq	%rdi, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>

<scan>:
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	notq	%rax
               	retq
               	cmpq	%rdi, <rip> # <addr>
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
               	cmpq	%rdi, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x64, %rcx, %rcx
               	addq	%rcx, %rax
               	cmpq	%rdi, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jl	<addr>
               	imulq	$0x3e8, %rcx, %rcx      # imm = 0x3E8
               	addq	%rax, %rcx
               	cmpq	%rdi, <rip> # <addr>
               	jmp	<addr>

<main>:
               	pushq	%rbx
               	movl	$0x1, %edx
               	movl	$0x2, %r10d
               	movl	$0x3, %esi
               	movl	$0x4, %r9d
               	leaq	<rip>, %rdi # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%r10, <rip> # <addr>
               	movq	%rsi, <rip> # <addr>
               	movq	%r9, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %r9
               	leaq	(%rcx,%r9), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%rdi,%rax,8), %rdx
               	cmpl	$0x3, %eax
               	movq	%rsi, %r9
               	cmovlq	%rax, %r9
               	imulq	(%r10,%r9,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r8,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	leaq	<rip>, %rdi # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rdx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	movl	$0x3, %r8d
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %r8
               	imulq	(%r10,%r8,8), %rcx
               	shlq	%rcx
               	addq	%rcx, %rdx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rdx, %rax
               	cmpq	%rax, %rbx
               	jne	<addr>
               	movl	$0x3, %esi
               	xorl	%eax, %eax
               	leaq	<rip>, %rdi # <addr>
               	movq	%rsi, %rcx
               	imulq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rdx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%rdi,%rax,8), %rcx
               	cmpl	$0x3, %eax
               	movq	%rsi, %r9
               	cmovlq	%rax, %r9
               	imulq	(%r10,%r9,8), %rcx
               	imulq	%rsi, %rcx
               	addq	%rcx, %rdx
               	cmpq	$0x0, (%r8,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rdx, %rax
               	cmpq	%rax, %rbx
               	jne	<addr>
               	movq	$-0x2, %r8
               	xorl	%eax, %eax
               	leaq	<rip>, %r9 # <addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	notq	%rcx
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	movl	<rip>, %ebx # <addr>
               	movq	%rax, %rdx
               	cmpl	%ebx, %eax
               	jge	<addr>
               	movq	(%r9,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	%cs:(%r10,%rax,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	%r8, (%r11,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	retq
               	movq	$-0x1, %rsi
               	xorl	%eax, %eax
               	leaq	<rip>, %r9 # <addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	notq	%rcx
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	movl	<rip>, %ebx # <addr>
               	movq	%rax, %rdx
               	cmpl	%ebx, %eax
               	jge	<addr>
               	movq	%cs:(%r9,%rax,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	movq	%rdi, %r8
               	imulq	(%r10,%rax,8), %r8
               	addq	%r8, %rdx
               	cmpq	%rsi, (%r11,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%ebx, %eax
               	jl	<addr>
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %r8 # <addr>
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	jge	<addr>
               	movq	%rax, %rcx
               	notq	%rcx
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rdx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%r8,%rax,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	(%r9,%rax,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x0, (%r10,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	(%r8,%rcx,8), %rsi
               	nopl	(%rax)
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	(%r9,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x1, (%r10,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	(%r8,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	(%r9,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x2, (%r10,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x3, %edi
               	movl	$0x4, %esi
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	%rsi, <rip> # <addr>
               	movl	$0x1, %edx
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r9 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rsi
               	leaq	(%rcx,%rsi), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%r8,%rax,8), %rdx
               	cmpl	$0x3, %eax
               	movq	%rdi, %rsi
               	cmovlq	%rax, %rsi
               	imulq	(%r10,%rsi,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r9,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rdi # <addr>
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%rdi,%rax,8), %rdx
               	movl	$0x3, %esi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rsi
               	imulq	(%r10,%rsi,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r8,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %rbx
               	jne	<addr>
               	movl	$0x3, %edx
               	xorl	%eax, %eax
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdx, %rcx
               	imulq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r9 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rsi
               	leaq	(%rcx,%rsi), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%r8,%rax,8), %rsi
               	cmpl	$0x3, %eax
               	movq	%rdx, %rdi
               	cmovlq	%rax, %rdi
               	imulq	(%r10,%rdi,8), %rsi
               	imulq	%rdx, %rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, (%r9,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %rbx
               	jne	<addr>
               	movq	$-0x2, %rsi
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r9 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	movl	<rip>, %ebx # <addr>
               	movq	%rcx, %rdx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	movq	(%r9,%rcx,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	movq	%rdi, %r8
               	imulq	(%r10,%rcx,8), %r8
               	addq	%r8, %rdx
               	cmpq	%rsi, (%r11,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	retq
               	movq	$-0x1, %rsi
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r9 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	movl	<rip>, %ebx # <addr>
               	movq	%rcx, %rdx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	movq	(%r9,%rcx,8), %rdi
               	testq	%rdi, %rdi
               	jl	<addr>
               	movq	%rdi, %r8
               	imulq	(%r10,%rcx,8), %r8
               	addq	%r8, %rdx
               	cmpq	%rsi, (%r11,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	%cs:(%r8,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	(%r9,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x0, (%r10,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	(%r8,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	(%r9,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x1, (%r10,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	(%r8,%rcx,8), %rsi
               	nopw	(%rax,%rax)
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	(%r9,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x2, (%r10,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	jne	<addr>
               	leaq	<rip>, %r8 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	notq	%rax
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	(%r8,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	%cs:(%r10,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x0, (%r9,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rdi # <addr>
               	movq	<rip>, %rcx # <addr>
               	shlq	%rcx
               	leaq	<rip>, %r8 # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	%cs:(%rdi,%rax,8), %rdx
               	movl	$0x3, %esi
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %rsi
               	imulq	(%r10,%rsi,8), %rdx
               	shlq	%rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%r8,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	retq
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$-0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%r11d, %ecx
               	jge	<addr>
               	movq	(%r9,%rcx,8), %rsi
               	testq	%rsi, %rsi
               	jl	<addr>
               	movq	%rsi, %rdi
               	imulq	%cs:(%r8,%rcx,8), %rdi
               	addq	%rdi, %rdx
               	cmpq	$0x0, (%r10,%rcx,8)
               	jl	<addr>
               	incq	%rcx
               	cmpl	%r11d, %ecx
               	jl	<addr>
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdi # <addr>
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rax, %rdx
               	leaq	(%rcx,%rdx), %rbx
               	leaq	<rip>, %r10 # <addr>
               	movl	<rip>, %r11d # <addr>
               	movq	%rax, %rcx
               	cmpl	%r11d, %eax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rdx
               	movl	$0x3, %r8d
               	cmpl	$0x3, %eax
               	cmovlq	%rax, %r8
               	imulq	(%r10,%r8,8), %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, (%rdi,%rax,8)
               	jl	<addr>
               	incq	%rax
               	cmpl	%r11d, %eax
               	jl	<addr>
               	addq	%rcx, %rax
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	retq
               	movl	$0x2, %edi
               	movq	$0x1, <rip> # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	$0x3, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	callq	<addr>
               	cmpq	$0x21c6, %rax           # imm = 0x21C6
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%rbx
               	retq
               	movq	$-0x2, %rdi
               	callq	<addr>
               	cmpq	$0x10e1, %rax           # imm = 0x10E1
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	movl	$0x1, %edx
               	imulq	$0xa, <rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %edx
               	imulq	$0x64, <rip>, %r8 # <addr>
               	addq	%r8, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %r8 # imm = 0x3E8
                                                # <addr>
               	addq	%r8, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	movl	$0x1, %edx
               	imulq	$0xa, <rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %edx
               	imulq	$0x64, <rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %rsi # imm = 0x3E8
                                                # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	notq	%rdx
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
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	$0x2, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x2, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x2, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	$0x2, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	$0x1, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x1, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x1, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	$0x0, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	%rsi, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	%rsi, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x1, %esi
               	imulq	$0xa, <rip>, %rdi # <addr>
               	imulq	%rdx, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %esi
               	imulq	$0x64, <rip>, %rdi # <addr>
               	imulq	%rdx, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %esi
               	imulq	$0x3e8, <rip>, %rdi # imm = 0x3E8
                                                # <addr>
               	imulq	%rdx, %rdi
               	addq	%rdi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %esi
               	jmp	<addr>
               	movl	$0x1, %edx
               	imulq	$0xa, <rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %edx
               	imulq	$0x64, <rip>, %rsi # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %rsi # imm = 0x3E8
                                                # <addr>
               	shlq	%rsi
               	addq	%rsi, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	imulq	$0xa, <rip>, %r10 # <addr>
               	addq	%r10, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %rsi
               	jmp	<addr>
               	movl	$0x2, %edx
               	imulq	$0x64, <rip>, %r10 # <addr>
               	addq	%r10, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %rsi
               	jmp	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %r10 # imm = 0x3E8
                                                # <addr>
               	addq	%r10, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %rsi
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	$0x2, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x2, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x2, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	$0x2, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	$0x1, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x1, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rax
               	cmpq	$0x1, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rax
               	cmpq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rcx
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rcx
               	cmpq	%rsi, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rcx
               	cmpq	%rsi, <rip> # <addr>
               	jmp	<addr>
               	notq	%rdx
               	jmp	<addr>
               	cmpq	%r8, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0xa, %rdx, %rdx
               	addq	%rdx, %rcx
               	cmpq	%r8, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x64, %rdx, %rdx
               	addq	%rdx, %rcx
               	cmpq	%r8, <rip> # <addr>
               	jl	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	jl	<addr>
               	imulq	$0x3e8, %rdx, %rdx      # imm = 0x3E8
               	addq	%rdx, %rcx
               	cmpq	%r8, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x1, %edx
               	imulq	$0xa, <rip>, %r9 # <addr>
               	imulq	%rsi, %r9
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %edx
               	imulq	$0x64, <rip>, %r9 # <addr>
               	imulq	%rsi, %r9
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %r9 # imm = 0x3E8
                                                # <addr>
               	imulq	%rsi, %r9
               	addq	%r9, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	movl	$0x1, %edx
               	imulq	$0xa, <rip>, %r8 # <addr>
               	shlq	%r8
               	addq	%r8, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x2, %edx
               	imulq	$0x64, <rip>, %r8 # <addr>
               	shlq	%r8
               	addq	%r8, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %r8 # imm = 0x3E8
                                                # <addr>
               	shlq	%r8
               	addq	%r8, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jl	<addr>
               	movl	$0x4, %edx
               	jmp	<addr>
               	imulq	$0xa, <rip>, %r11 # <addr>
               	addq	%r11, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %r9
               	jmp	<addr>
               	imulq	$0x64, <rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%r10, %r9
               	jmp	<addr>
               	movl	$0x3, %edx
               	imulq	$0x3e8, <rip>, %r10 # imm = 0x3E8
                                                # <addr>
               	addq	%r10, %rcx
               	cmpq	$0x0, <rip> # <addr>
               	jge	<addr>
               	movq	%rdx, %r9
               	jmp	<addr>
