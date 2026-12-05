
atomic_contention.x64:	file format elf64-x86-64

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

<worker>:
               	subq	$0x18, %rsp
               	movl	$0x1, %eax
               	movl	%edi, %ecx
               	shlxq	%rcx, %rax, %r11
               	xorl	%r10d, %r10d
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	movq	%r10, 0x8(%rsp)
               	movq	(%r9), %rcx
               	leaq	<rip>, %rax # <addr>
               	movl	$0x1, %edx
               	movq	%r11, (%rsp)
               	lock
               	addq	%rdx, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock
               	subq	%rdx, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock
               	addw	%dx, (%rax)
               	leaq	<rip>, %rsi # <addr>
               	movq	(%rsp), %r11
               	movq	%r9, (%rsp)
               	lock
               	xorl	%r11d, (%rsi)
               	lock
               	xorl	%r11d, (%rsi)
               	movq	0x8(%rsp), %r10
               	movq	(%rsp), %r9
               	leaq	0x1(%rcx), %rsi
               	movq	%r10, 0x8(%rsp)
               	movq	%r11, (%rsp)
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%r9)
               	cmpq	%rcx, %rax
               	sete	%sil
               	movzbq	%sil, %rsi
               	testq	%rsi, %rsi
               	cmoveq	%rax, %rcx
               	movq	0x8(%rsp), %r10
               	movq	(%rsp), %r11
               	testl	%esi, %esi
               	je	<addr>
               	movq	%r10, (%rsp)
               	movq	%rdx, %rax
               	xchgl	%eax, (%rdi)
               	movq	(%rsp), %r10
               	nopl	(%rax,%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, (%rdi)
               	movq	%r10, (%rsp)
               	movq	%rdx, %rax
               	xchgb	%al, (%r8)
               	testb	$-0x1, %al
               	movq	(%rsp), %r10
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%r8)
               	incq	%r10
               	cmpl	$0x2710, %r10d          # imm = 0x2710
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x28, %rsp
               	pushq	%r12
               	pushq	%rbx
               	xorl	%edi, %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%r12, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%r12, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %r12
               	testq	%rbx, %rbx
               	je	<addr>
               	testq	%r12, %r12
               	jne	<addr>
               	movl	$0x66, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x1, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x2, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x18(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x3, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	movq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	0x20(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	0x28(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x9c40, %rax           # imm = 0x9C40
               	je	<addr>
               	movl	$0x67, %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x9c40, %rax           # imm = 0x9C40
               	je	<addr>
               	movl	$0x68, %eax
               	jmp	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x69, %eax
               	jmp	<addr>
               	movswq	<rip>, %rax # <addr>
               	cmpl	$0xffff9c40, %eax       # imm = 0xFFFF9C40
               	je	<addr>
               	movl	$0x6a, %eax
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x6b, %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x9c40, %rax           # imm = 0x9C40
               	je	<addr>
               	movl	$0x6c, %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x9c40, %rax           # imm = 0x9C40
               	je	<addr>
               	movl	$0x6d, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
