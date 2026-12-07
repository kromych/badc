
inline_asm_a64_vector_w.x64:	file format elf64-x86-64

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
               	movw	$0x1403, (%rsp)         # imm = 0x1403
               	movw	$0xeff0, 0x10(%rsp)     # imm = 0xEFF0
               	movw	$0x3625, 0x2(%rsp)      # imm = 0x3625
               	movw	$0xedee, 0x12(%rsp)     # imm = 0xEDEE
               	movw	$0x5847, 0x4(%rsp)      # imm = 0x5847
               	movw	$0xebec, 0x14(%rsp)     # imm = 0xEBEC
               	movw	$0x7a69, 0x6(%rsp)      # imm = 0x7A69
               	movw	$0xe9ea, 0x16(%rsp)     # imm = 0xE9EA
               	movw	$0x9c8b, 0x8(%rsp)      # imm = 0x9C8B
               	movw	$0xe7e8, 0x18(%rsp)     # imm = 0xE7E8
               	movw	$0xbead, 0xa(%rsp)      # imm = 0xBEAD
               	movw	$0xe5e6, 0x1a(%rsp)     # imm = 0xE5E6
               	movw	$0xe0cf, 0xc(%rsp)      # imm = 0xE0CF
               	movw	$0xe3e4, 0x1c(%rsp)     # imm = 0xE3E4
               	movw	$0x2f1, 0xe(%rsp)       # imm = 0x2F1
               	movw	$0xe1e2, 0x1e(%rsp)     # imm = 0xE1E2
               	movw	$0xfbf3, 0x20(%rsp)     # imm = 0xFBF3
               	movw	$0xdbcb, 0x22(%rsp)     # imm = 0xDBCB
               	movw	$0xb3ab, 0x24(%rsp)     # imm = 0xB3AB
               	movw	$0x9383, 0x26(%rsp)     # imm = 0x9383
               	movw	$0x7b63, 0x28(%rsp)     # imm = 0x7B63
               	movw	$0x5b4b, 0x2a(%rsp)     # imm = 0x5B4B
               	movw	$0x32b, 0x2c(%rsp)      # imm = 0x32B
               	movw	$0xe313, 0x2e(%rsp)     # imm = 0xE313
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rcx
               	movzbq	0x10(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x2a, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
