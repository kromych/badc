
unknown_size_struct_array_counts_what_its_fill_reaches.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x6564, %eax           # imm = 0x6564
               	movzbq	<rip>, %rcx # <addr>
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x6564, %eax           # imm = 0x6564
               	movzbq	<rip>, %rcx # <addr>
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x6564, %eax           # imm = 0x6564
               	movzbq	<rip>, %rcx # <addr>
               	xorl	$0x66, %ecx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movw	$0x6261, (%rsp)         # imm = 0x6261
               	movb	%al, 0x2(%rsp)
               	movl	$0x1, 0x4(%rsp)
               	movw	$0x6564, 0x8(%rsp)      # imm = 0x6564
               	movb	%al, 0xa(%rsp)
               	movl	$0x7, 0xc(%rsp)
               	leaq	0x10(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movw	$0x6564, 0x18(%rsp)     # imm = 0x6564
               	movb	%al, 0x1a(%rsp)
               	movl	$0x2, 0x1c(%rsp)
               	movzwq	<rip>, %rcx # <addr>
               	xorl	$0x6564, %ecx           # imm = 0x6564
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x14, <rip> # <addr>
               	jne	<addr>
               	movzwq	<rip>, %rcx # <addr>
               	xorl	$0x6665, %ecx           # imm = 0x6665
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	cmpw	$0x6261, (%rsp)         # imm = 0x6261
               	jne	<addr>
               	cmpl	$0x1, 0x4(%rsp)
               	jne	<addr>
               	cmpw	$0x6564, 0x8(%rsp)      # imm = 0x6564
               	jne	<addr>
               	cmpl	$0x7, 0xc(%rsp)
               	jne	<addr>
               	cmpw	$0x6564, 0x18(%rsp)     # imm = 0x6564
               	je	<addr>
               	movl	$0xe, %eax
               	jmp	<addr>
               	movl	$0xa, %eax
               	jmp	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x6564, %eax           # imm = 0x6564
               	movzbq	<rip>, %rcx # <addr>
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x7978, %eax           # imm = 0x7978
               	movzbq	<rip>, %rcx # <addr>
               	xorl	$0x7a, %ecx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x6564, %eax           # imm = 0x6564
               	movzbq	<rip>, %rcx # <addr>
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x7978, %eax           # imm = 0x7978
               	movzbq	<rip>, %rcx # <addr>
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x666564, %eax         # imm = 0x666564
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x71, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	leaq	0x8(%rax), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	jmp	<addr>
               	movzwq	<rip>, %rax # <addr>
               	xorl	$0x6665, %eax           # imm = 0x6665
               	movzbq	<rip>, %rcx # <addr>
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movzwq	(%rax), %rcx
               	xorl	$0x6261, %ecx           # imm = 0x6261
               	movzbq	0x2(%rax), %rdx
               	orl	%edx, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x1, 0x4(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movzwq	0x8(%rax), %rcx
               	xorl	$0x6564, %ecx           # imm = 0x6564
               	movzbq	0xa(%rax), %rdx
               	orl	%edx, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x2, 0xc(%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x9, %eax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
