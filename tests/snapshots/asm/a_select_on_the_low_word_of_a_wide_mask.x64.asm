
a_select_on_the_low_word_of_a_wide_mask.x64:	file format elf64-x86-64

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

<sign_word>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	andl	$0x80000000, %edi       # imm = 0x80000000
               	testl	%edi, %edi
               	movq	%rdx, %rax
               	cmovneq	%rsi, %rax
               	retq

<two_bits>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	movabsq	$-0x7fffffff80000000, %rax # imm = 0x8000000080000000
               	andq	%rdi, %rax
               	testl	%eax, %eax
               	movq	%rdx, %rax
               	cmovneq	%rsi, %rax
               	retq

<low_bit>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	testb	$0x1, %dil
               	movq	%rdx, %rax
               	cmovneq	%rsi, %rax
               	retq

<low_mask>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	testl	$0xffff8000, %edi       # imm = 0xFFFF8000
               	movq	%rdx, %rax
               	cmovneq	%rsi, %rax
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rax # <addr>
               	movq	%rbx, %rcx
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	movq	(%rax), %rbp
               	movq	%rbp, %rdi
               	movl	$0x1, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpl	(%rcx,%rbx,4), %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movl	$0x1, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpl	(%rcx,%rbx,4), %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movl	$0x1, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpl	(%rcx,%rbx,4), %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movl	$0x1, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpl	(%rcx,%rbx,4), %eax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0x6, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	leal	0x1f(%rbx), %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	leal	0x15(%rbx), %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	leal	0xb(%rbx), %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	leal	0x1(%rbx), %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
