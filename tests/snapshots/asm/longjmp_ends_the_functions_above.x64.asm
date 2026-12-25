
longjmp_ends_the_functions_above.x64:	file format elf64-x86-64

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

<dive>:
               	subq	$0x108, %rsp            # imm = 0x108
               	movb	%dil, (%rsp)
               	addl	$0x1, <rip> # <addr>
               	testl	%edi, %edi
               	je	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x64, %edi
               	je	<addr>
               	leal	-0x1(%rdi), %eax
               	movb	%al, 0x40(%rsp)
               	addl	$0x1, <rip> # <addr>
               	testl	%eax, %eax
               	je	<addr>
               	nop
               	cmpl	$0x64, %eax
               	je	<addr>
               	decl	%eax
               	movb	%al, %cs:0x80(%rsp)
               	addl	$0x1, <rip> # <addr>
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x64, %eax
               	je	<addr>
               	decl	%eax
               	movb	%al, 0xc0(%rsp)
               	addl	$0x1, <rip> # <addr>
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x64, %eax
               	je	<addr>
               	leal	-0x1(%rax), %edi
               	callq	<addr>
               	movsbq	0xc0(%rsp), %rax
               	addl	$0xfffffc18, %eax       # imm = 0xFFFFFC18
               	movl	%eax, <rip> # <addr>
               	movsbq	0x80(%rsp), %rax
               	addl	$0xfffffc18, %eax       # imm = 0xFFFFFC18
               	movl	%eax, <rip> # <addr>
               	movsbq	0x40(%rsp), %rax
               	addl	$0xfffffc18, %eax       # imm = 0xFFFFFC18
               	movl	%eax, <rip> # <addr>
               	movsbq	(%rsp), %rax
               	addl	$0xfffffc18, %eax       # imm = 0xFFFFFC18
               	movl	%eax, <rip> # <addr>
               	addq	$0x108, %rsp            # imm = 0x108
               	retq
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x7, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x7, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x7, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	ud2
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x7, %esi
               	callq	<addr>
               	ud2

<compare>:
               	pushq	%rax
               	movl	(%rdi), %eax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	(%rsi), %ecx
               	cmpl	$0x3, %ecx
               	je	<addr>
               	subl	%ecx, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x9, %esi
               	callq	<addr>
               	ud2

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	movl	$0x0, -0x30(%rbp)
               	movl	$0x0, -0x28(%rbp)
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	-0x30(%rbp), %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	leave
               	retq
               	movl	-0x30(%rbp), %ecx
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	leave
               	retq
               	movl	-0x30(%rbp), %ecx
               	cmpl	$0x2, %ecx
               	jne	<addr>
               	cmpl	$-0x4, %eax
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	leave
               	retq
               	movl	-0x30(%rbp), %ecx
               	cmpl	$0x3, %ecx
               	jne	<addr>
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	leave
               	retq
               	movl	-0x30(%rbp), %eax
               	incl	%eax
               	movl	%eax, -0x30(%rbp)
               	movl	-0x30(%rbp), %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x5, %edi
               	callq	<addr>
               	movl	-0x30(%rbp), %eax
               	cmpl	$0x2, %eax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %r10
               	movq	%r10, 0x8(%rsp)
               	testl	%r10d, %r10d
               	jne	<addr>
               	movl	$0x67, %edi
               	callq	<addr>
               	movq	0x8(%rsp), %rax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	leave
               	retq
               	movl	-0x30(%rbp), %eax
               	cmpl	$0x3, %eax
               	jne	<addr>
               	leaq	-0x18(%rbp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movl	0x10(%rax), %r10d
               	movl	%r10d, 0x10(%rdi)
               	movl	$0x5, %esi
               	movl	$0x4, %edx
               	leaq	-<rip>, %rcx # <addr>
               	callq	<addr>
               	movl	$0x6, %eax
               	leave
               	retq
               	movl	$0x0, -0x20(%rbp)
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movl	-0x28(%rbp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, -0x28(%rbp)
               	movl	-0x20(%rbp), %eax
               	incl	%eax
               	movl	%eax, -0x20(%rbp)
               	movl	-0x20(%rbp), %eax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	movl	-0x28(%rbp), %eax
               	cmpl	$0x6, %eax
               	jne	<addr>
               	movl	-0x30(%rbp), %eax
               	cmpl	$0x4, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x7, %eax
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	$-0x4, %rsi
               	callq	<addr>
               	ud2
               	leal	0x1(%rax), %esi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	ud2
