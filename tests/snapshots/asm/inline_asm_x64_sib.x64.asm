
inline_asm_x64_sib.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x8, %rsp
               	pushq	%rbx
               	movl	$0x200, %ecx            # imm = 0x200
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	movl	$0x1000, %r11d          # imm = 0x1000
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm3
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm3, (%rsi)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x5, %r11d
               	movq	(%r10,%r11,8), %rax
               	cmpq	$0x1005, %rax           # imm = 0x1005
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x5, %r11d
               	movq	0x10(%r10,%r11,8), %rax
               	cmpq	$0x1007, %rax           # imm = 0x1007
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x18, %r11d
               	movq	(%r10,%r11), %rax
               	cmpq	$0x1003, %rax           # imm = 0x1003
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x2, %r11d
               	movl	(%r10,%r11,4), %eax
               	cmpq	$0x1001, %rax           # imm = 0x1001
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	leaq	<rip>, %rax # <addr>
               	movl	$0x4, %ebx
               	movl	$0xf00d, %ecx           # imm = 0xF00D
               	movq	%rcx, 0x8(%rax,%rbx,2)
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xf00d, %rax           # imm = 0xF00D
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x3, %r11d
               	leaq	0x8(%r10,%r11,8), %rcx
               	addq	$0x20, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	movl	$0x2a, %eax
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
