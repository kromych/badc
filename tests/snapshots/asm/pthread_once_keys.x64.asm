
pthread_once_keys.x64:	file format elf64-x86-64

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

<init>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	xorl	%esi, %esi
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq

<call_once>:
               	pushq	%rax
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq

<destroy>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	addl	(%rbx), %eax
               	movl	%eax, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	popq	%rbx
               	jmp	<addr>

<destroy_again>:
               	subq	$0x18, %rsp
               	movq	%rdi, 0x8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	<rip>, %edi # <addr>
               	movq	0x8(%rsp), %rsi
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	addq	$0x18, %rsp
               	jmp	<addr>

<never>:
               	pushq	%rax
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	addl	$0x64, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	popq	%r11
               	jmp	<addr>

<ends_process>:
               	pushq	%rax
               	movl	$0x63, %edi
               	callq	<addr>
               	ud2

<use_keys>:
               	subq	$0x18, %rsp
               	movq	%rdi, 0x8(%rsp)
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	movq	0x8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	cmpq	0x8(%rsp), %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	movq	0x8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	cmpq	0x8(%rsp), %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq

<no_value>:
               	xorl	%eax, %eax
               	retq

<set_again>:
               	pushq	%rax
               	movq	%rdi, %rsi
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq

<outlives_key>:
               	pushq	%rax
               	movq	%rdi, %rsi
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq

<main>:
               	subq	$0x58, %rsp
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x79, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x18(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x20(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x28(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x30(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x38(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7b, %eax
               	addq	$0x58, %rsp
               	retq
               	movq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x20(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x28(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x30(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x38(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x40(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x48(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x7c, %eax
               	addq	$0x58, %rsp
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x7d, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7e, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x7f, %eax
               	addq	$0x58, %rsp
               	retq
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x800000004, %rax      # imm = 0x800000004
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x83, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x84, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x85, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x86, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x87, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	%eax, %edi
               	je	<addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	$0x88, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0xc(%rax), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8a, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8c, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x4(%rax), %rcx
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x10(%rsp), %rdi
               	leaq	0x8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8e, %eax
               	addq	$0x58, %rsp
               	retq
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x8f, %eax
               	addq	$0x58, %rsp
               	retq
               	movq	0x18(%rsp), %rdi
               	leaq	0x8(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x91, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	<rip>, %ecx # <addr>
               	movl	<rip>, %eax # <addr>
               	orl	<rip>, %eax # <addr>
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x92, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	$0xc, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x93, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x95, %eax
               	addq	$0x58, %rsp
               	retq
               	movq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x96, %eax
               	addq	$0x58, %rsp
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x97, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x99, %eax
               	addq	$0x58, %rsp
               	retq
               	movq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9a, %eax
               	addq	$0x58, %rsp
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x9b, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9d, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	nopl	(%rax)
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa2, %eax
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	$0x2, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa7, %eax
               	addq	$0x58, %rsp
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0xa8, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb5, %eax
               	addq	$0x58, %rsp
               	retq
               	movl	<rip>, %edi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb6, %eax
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x58, %rsp
               	retq
