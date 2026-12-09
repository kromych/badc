
inline_asm_x64_string_ops.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	leaq	0x20(%rsp), %rax
               	movl	$0x4, %ecx
               	movq	%rax, %rdi
               	movl	$0xa5a5a5a5, %eax       # imm = 0xA5A5A5A5
               	rep		stosl	%eax, %es:(%rdi)
               	movl	0x20(%rsp), %eax
               	cmpl	$0xa5a5a5a5, %eax       # imm = 0xA5A5A5A5
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	0x24(%rsp), %eax
               	cmpl	$0xa5a5a5a5, %eax       # imm = 0xA5A5A5A5
               	jne	<addr>
               	movl	0x28(%rsp), %eax
               	cmpl	$0xa5a5a5a5, %eax       # imm = 0xA5A5A5A5
               	jne	<addr>
               	movl	0x2c(%rsp), %eax
               	cmpl	$0xa5a5a5a5, %eax       # imm = 0xA5A5A5A5
               	jne	<addr>
               	movw	$0x6261, 0x8(%rsp)      # imm = 0x6261
               	movw	$0x0, 0x10(%rsp)
               	movw	$0x6463, 0xa(%rsp)      # imm = 0x6463
               	movw	$0x0, 0x12(%rsp)
               	leaq	0x8(%rsp), %rax
               	leaq	0x10(%rsp), %rcx
               	movw	$0x6665, 0xc(%rsp)      # imm = 0x6665
               	movw	$0x0, 0x14(%rsp)
               	movl	$0x6, %edx
               	movq	%rcx, %rdi
               	movq	%rax, %rsi
               	movq	%rdx, %rcx
               	rep		movsb	(%rsi), %es:(%rdi)
               	movsbq	0x10(%rsp), %rax
               	cmpl	$0x61, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
               	movsbq	0x11(%rsp), %rax
               	cmpl	$0x62, %eax
               	jne	<addr>
               	movsbq	0x12(%rsp), %rax
               	cmpl	$0x63, %eax
               	jne	<addr>
               	movsbq	0x13(%rsp), %rax
               	cmpl	$0x64, %eax
               	jne	<addr>
               	movsbq	0x14(%rsp), %rax
               	cmpl	$0x65, %eax
               	jne	<addr>
               	movsbq	0x15(%rsp), %rax
               	cmpl	$0x66, %eax
               	jne	<addr>
               	leaq	0x8(%rsp), %rax
               	movl	$0x6, %ecx
               	movq	%rax, %rdi
               	movl	$0x64, %eax
               	repne		scasb	%es:(%rdi), %al
               	cmpq	$0x2, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rax
               	movl	$0x12340000, 0x18(%rsp) # imm = 0x12340000
               	movq	%rax, %rdi
               	movl	$0xbeef, %eax           # imm = 0xBEEF
               	stosw	%ax, %es:(%rdi)
               	movzwq	0x18(%rsp), %rax
               	cmpl	$0xbeef, %eax           # imm = 0xBEEF
               	jne	<addr>
               	movzwq	0x1a(%rsp), %rax
               	cmpl	$0x1234, %eax           # imm = 0x1234
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x38, %rsp
               	retq
               	fninit
               	movl	$0x2a, %eax
               	addq	$0x38, %rsp
               	retq
