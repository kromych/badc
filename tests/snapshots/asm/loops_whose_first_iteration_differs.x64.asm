
loops_whose_first_iteration_differs.x64:	file format elf64-x86-64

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

<every_nth>:
               	xorl	%eax, %eax
               	leaq	-0x1(%rcx), %rdx
               	movq	%rax, %rcx
               	addq	%rsi, %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	cmpq	$0x40, %rcx
               	jae	<addr>
               	movb	$0x1, (%rdi,%rcx)
               	leaq	0x1(%rcx), %rsi
               	incq	%rax
               	movq	%rdx, %rcx
               	addq	%rsi, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	addq	%rsi, %rax
               	retq

<separated>:
               	movl	$0x1, %edx
               	xorl	%r9d, %r9d
               	movq	%r9, %rax
               	movq	%r9, %r8
               	jmp	<addr>
               	leaq	0x1(%r10), %r8
               	movl	(%rsi,%rax,4), %r11d
               	addl	$0x30, %r11d
               	movb	%r11b, (%rdi,%r10)
               	incq	%rax
               	cmpl	$0x5, %eax
               	jge	<addr>
               	testq	%rdx, %rdx
               	je	<addr>
               	cmpl	%ecx, (%rsi,%rax,4)
               	je	<addr>
               	movq	%r8, %r10
               	movq	%r9, %rdx
               	jmp	<addr>
               	leaq	0x1(%r8), %r10
               	movb	$0x2c, (%rdi,%r8)
               	cmpl	%ecx, (%rsi,%rax,4)
               	jne	<addr>
               	movq	%r10, %r8
               	movb	$0x0, (%rdi,%r8)
               	movq	%r8, %rax
               	retq
               	movl	%r8d, %eax
               	notl	%eax
               	retq

<main>:
               	subq	$0x68, %rsp
               	leaq	0x20(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movups	%xmm14, 0x10(%rdi)
               	movups	%xmm14, 0x20(%rdi)
               	movups	%xmm14, 0x30(%rdi)
               	movl	$0x5, %esi
               	movl	$0x40, %edx
               	movl	$0x7, %ecx
               	callq	<addr>
               	movq	%rax, %rdx
               	movl	$0x2366, %ecx           # imm = 0x2366
               	cmpq	%rcx, %rdx
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movq	%rcx, %rdx
               	cmpb	$0x0, 0x20(%rsp,%rax)
               	movq	%rcx, %rsi
               	cmovneq	%rax, %rsi
               	addq	%rsi, %rdx
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	cmpq	$0x129, %rdx            # imm = 0x129
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x129, %ecx            # imm = 0x129
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	0x20(%rsp), %rdi
               	movl	$0x40, %esi
               	movl	$0x40, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %rdx
               	cmpq	$0x40, %rdx
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x40, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	0x20(%rsp), %rdi
               	movl	$0x3, %esi
               	movl	$0x40, %edx
               	movq	$-0x1, %rcx
               	callq	<addr>
               	movq	%rax, %rdx
               	cmpq	$0x3ec, %rdx            # imm = 0x3EC
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3ec, %ecx            # imm = 0x3EC
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x5, %edx
               	movl	$0x9, %ecx
               	callq	<addr>
               	movslq	%eax, %rdx
               	cmpl	$0x9, %edx
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x9, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%edx, %edx
               	cmpb	$0x33, (%rsp)
               	jne	<addr>
               	cmpb	$0x2c, 0x1(%rsp)
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	je	<addr>
               	cmpb	$0x35, 0x8(%rsp)
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	je	<addr>
               	cmpb	$0x0, 0x9(%rsp)
               	sete	%dl
               	movzbq	%dl, %rdx
               	cmpl	$0x1, %edx
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x5, %edx
               	movl	$0x4, %ecx
               	callq	<addr>
               	movslq	%eax, %rdx
               	cmpl	$0x4, %edx
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x4, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x5, %edx
               	movl	$0x3, %ecx
               	callq	<addr>
               	movslq	%eax, %rdx
               	movq	$-0x1, %rcx
               	cmpl	%ecx, %edx
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	addq	$0x68, %rsp
               	retq
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
