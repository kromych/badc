
two_stored_doubles_read_as_a_vector.x64:	file format elf64-x86-64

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

<build>:
               	subq	$0x428, %rsp            # imm = 0x428
               	movsd	<rip>, %xmm0
               	movsd	(%rdi), %xmm14
               	movsd	%xmm14, 0x88(%rsp)
               	movsd	0x8(%rdi), %xmm14
               	movsd	%xmm14, 0x80(%rsp)
               	movsd	0x10(%rdi), %xmm1
               	movsd	0x18(%rdi), %xmm14
               	movsd	%xmm14, 0x78(%rsp)
               	movsd	0x20(%rdi), %xmm14
               	movsd	%xmm14, 0x70(%rsp)
               	movsd	0x28(%rdi), %xmm14
               	movsd	%xmm14, 0x68(%rsp)
               	movsd	0x30(%rdi), %xmm14
               	movsd	%xmm14, 0x60(%rsp)
               	movsd	0x38(%rdi), %xmm14
               	movsd	%xmm14, 0x58(%rsp)
               	movsd	0x40(%rdi), %xmm14
               	movsd	%xmm14, 0x50(%rsp)
               	movsd	0x48(%rdi), %xmm14
               	movsd	%xmm14, 0x48(%rsp)
               	movsd	0x50(%rdi), %xmm14
               	movsd	%xmm14, 0x40(%rsp)
               	movsd	0x58(%rdi), %xmm14
               	movsd	%xmm14, 0x38(%rsp)
               	movsd	0x60(%rdi), %xmm14
               	movsd	%xmm14, 0x30(%rsp)
               	movsd	0x68(%rdi), %xmm14
               	movsd	%xmm14, 0x28(%rsp)
               	movsd	0x70(%rdi), %xmm14
               	movsd	%xmm14, 0x20(%rsp)
               	movsd	0x78(%rdi), %xmm2
               	movsd	0x80(%rdi), %xmm3
               	movsd	0x88(%rdi), %xmm4
               	movsd	0x90(%rdi), %xmm5
               	movsd	0x98(%rdi), %xmm6
               	movsd	0xa0(%rdi), %xmm7
               	movsd	0xa8(%rdi), %xmm8
               	movsd	0xb0(%rdi), %xmm9
               	movsd	0xb8(%rdi), %xmm10
               	movsd	0xc0(%rdi), %xmm11
               	movsd	0xc8(%rdi), %xmm12
               	movsd	0xd0(%rdi), %xmm13
               	movsd	0xd8(%rdi), %xmm14
               	movsd	%xmm14, 0x418(%rsp)
               	movsd	0xe0(%rdi), %xmm14
               	movsd	%xmm14, 0x410(%rsp)
               	movsd	0xe8(%rdi), %xmm14
               	movsd	%xmm14, 0x408(%rsp)
               	movsd	0xf0(%rdi), %xmm14
               	movsd	%xmm14, 0x400(%rsp)
               	movsd	0xf8(%rdi), %xmm14
               	movsd	%xmm14, 0x3f8(%rsp)
               	movsd	0x100(%rdi), %xmm14
               	movsd	%xmm14, 0x3f0(%rsp)
               	movsd	0x108(%rdi), %xmm14
               	movsd	%xmm14, 0x3e8(%rsp)
               	movsd	0x110(%rdi), %xmm14
               	movsd	%xmm14, 0x3e0(%rsp)
               	movsd	0x118(%rdi), %xmm14
               	movsd	%xmm14, 0x3d8(%rsp)
               	movsd	0x120(%rdi), %xmm14
               	movsd	%xmm14, 0x3d0(%rsp)
               	movsd	0x128(%rdi), %xmm14
               	movsd	%xmm14, 0x3c8(%rsp)
               	movsd	0x130(%rdi), %xmm14
               	movsd	%xmm14, 0x3c0(%rsp)
               	movsd	0x138(%rdi), %xmm14
               	movsd	%xmm14, 0x3b8(%rsp)
               	movsd	0x140(%rdi), %xmm14
               	movsd	%xmm14, 0x3b0(%rsp)
               	movsd	0x148(%rdi), %xmm14
               	movsd	%xmm14, 0x3a8(%rsp)
               	movsd	0x150(%rdi), %xmm14
               	movsd	%xmm14, 0x3a0(%rsp)
               	movsd	0x158(%rdi), %xmm14
               	movsd	%xmm14, 0x398(%rsp)
               	movsd	0x160(%rdi), %xmm14
               	movsd	%xmm14, 0x390(%rsp)
               	movsd	0x168(%rdi), %xmm14
               	movsd	%xmm14, 0x388(%rsp)
               	movsd	0x170(%rdi), %xmm14
               	movsd	%xmm14, 0x380(%rsp)
               	movsd	0x178(%rdi), %xmm14
               	movsd	%xmm14, 0x378(%rsp)
               	movsd	0x180(%rdi), %xmm14
               	movsd	%xmm14, 0x370(%rsp)
               	movsd	0x188(%rdi), %xmm14
               	movsd	%xmm14, 0x368(%rsp)
               	movsd	0x190(%rdi), %xmm14
               	movsd	%xmm14, 0x360(%rsp)
               	movsd	0x198(%rdi), %xmm14
               	movsd	%xmm14, 0x358(%rsp)
               	movsd	0x1a0(%rdi), %xmm14
               	movsd	%xmm14, 0x350(%rsp)
               	movsd	0x1a8(%rdi), %xmm14
               	movsd	%xmm14, 0x348(%rsp)
               	movsd	0x1b0(%rdi), %xmm14
               	movsd	%xmm14, 0x340(%rsp)
               	movsd	0x1b8(%rdi), %xmm14
               	movsd	%xmm14, 0x338(%rsp)
               	movsd	0x1c0(%rdi), %xmm14
               	movsd	%xmm14, 0x330(%rsp)
               	movsd	0x1c8(%rdi), %xmm14
               	movsd	%xmm14, 0x328(%rsp)
               	movsd	0x1d0(%rdi), %xmm14
               	movsd	%xmm14, 0x320(%rsp)
               	movsd	0x1d8(%rdi), %xmm14
               	movsd	%xmm14, 0x318(%rsp)
               	movsd	0x1e0(%rdi), %xmm14
               	movsd	%xmm14, 0x310(%rsp)
               	movsd	0x1e8(%rdi), %xmm14
               	movsd	%xmm14, 0x308(%rsp)
               	movsd	0x1f0(%rdi), %xmm14
               	movsd	%xmm14, 0x300(%rsp)
               	movsd	0x1f8(%rdi), %xmm14
               	movsd	%xmm14, 0x2f8(%rsp)
               	movsd	0x200(%rdi), %xmm14
               	movsd	%xmm14, 0x2f0(%rsp)
               	movsd	0x208(%rdi), %xmm14
               	movsd	%xmm14, 0x2e8(%rsp)
               	movsd	0x210(%rdi), %xmm14
               	movsd	%xmm14, 0x2e0(%rsp)
               	movsd	0x218(%rdi), %xmm14
               	movsd	%xmm14, 0x2d8(%rsp)
               	movsd	0x220(%rdi), %xmm14
               	movsd	%xmm14, 0x2d0(%rsp)
               	movsd	0x228(%rdi), %xmm14
               	movsd	%xmm14, 0x2c8(%rsp)
               	movsd	0x230(%rdi), %xmm14
               	movsd	%xmm14, 0x2c0(%rsp)
               	movsd	0x238(%rdi), %xmm14
               	movsd	%xmm14, 0x2b8(%rsp)
               	movsd	0x240(%rdi), %xmm14
               	movsd	%xmm14, 0x2b0(%rsp)
               	movsd	0x248(%rdi), %xmm14
               	movsd	%xmm14, 0x2a8(%rsp)
               	movsd	0x250(%rdi), %xmm14
               	movsd	%xmm14, 0x2a0(%rsp)
               	movsd	0x258(%rdi), %xmm14
               	movsd	%xmm14, 0x298(%rsp)
               	movsd	0x260(%rdi), %xmm14
               	movsd	%xmm14, 0x290(%rsp)
               	movsd	0x268(%rdi), %xmm14
               	movsd	%xmm14, 0x288(%rsp)
               	movsd	0x270(%rdi), %xmm14
               	movsd	%xmm14, 0x280(%rsp)
               	movsd	0x278(%rdi), %xmm14
               	movsd	%xmm14, 0x278(%rsp)
               	movsd	0x280(%rdi), %xmm14
               	movsd	%xmm14, 0x270(%rsp)
               	movsd	0x288(%rdi), %xmm14
               	movsd	%xmm14, 0x268(%rsp)
               	movsd	0x290(%rdi), %xmm14
               	movsd	%xmm14, 0x260(%rsp)
               	movsd	0x298(%rdi), %xmm14
               	movsd	%xmm14, 0x258(%rsp)
               	movsd	0x2a0(%rdi), %xmm14
               	movsd	%xmm14, 0x250(%rsp)
               	movsd	0x2a8(%rdi), %xmm14
               	movsd	%xmm14, 0x248(%rsp)
               	movsd	0x2b0(%rdi), %xmm14
               	movsd	%xmm14, 0x240(%rsp)
               	movsd	0x2b8(%rdi), %xmm14
               	movsd	%xmm14, 0x238(%rsp)
               	movsd	0x2c0(%rdi), %xmm14
               	movsd	%xmm14, 0x230(%rsp)
               	movsd	0x2c8(%rdi), %xmm14
               	movsd	%xmm14, 0x228(%rsp)
               	movsd	0x2d0(%rdi), %xmm14
               	movsd	%xmm14, 0x220(%rsp)
               	movsd	0x2d8(%rdi), %xmm14
               	movsd	%xmm14, 0x218(%rsp)
               	movsd	0x2e0(%rdi), %xmm14
               	movsd	%xmm14, 0x210(%rsp)
               	movsd	0x2e8(%rdi), %xmm14
               	movsd	%xmm14, 0x208(%rsp)
               	movsd	0x2f0(%rdi), %xmm14
               	movsd	%xmm14, 0x200(%rsp)
               	movsd	0x2f8(%rdi), %xmm14
               	movsd	%xmm14, 0x1f8(%rsp)
               	movsd	0x300(%rdi), %xmm14
               	movsd	%xmm14, 0x1f0(%rsp)
               	movsd	0x308(%rdi), %xmm14
               	movsd	%xmm14, 0x1e8(%rsp)
               	movsd	0x310(%rdi), %xmm14
               	movsd	%xmm14, 0x1e0(%rsp)
               	movsd	0x318(%rdi), %xmm14
               	movsd	%xmm14, 0x1d8(%rsp)
               	movsd	0x320(%rdi), %xmm14
               	movsd	%xmm14, 0x1d0(%rsp)
               	movsd	0x328(%rdi), %xmm14
               	movsd	%xmm14, 0x1c8(%rsp)
               	movsd	0x330(%rdi), %xmm14
               	movsd	%xmm14, 0x1c0(%rsp)
               	movsd	0x338(%rdi), %xmm14
               	movsd	%xmm14, 0x1b8(%rsp)
               	movsd	0x340(%rdi), %xmm14
               	movsd	%xmm14, 0x1b0(%rsp)
               	movsd	0x348(%rdi), %xmm14
               	movsd	%xmm14, 0x1a8(%rsp)
               	movsd	0x350(%rdi), %xmm14
               	movsd	%xmm14, 0x1a0(%rsp)
               	movsd	0x358(%rdi), %xmm14
               	movsd	%xmm14, 0x198(%rsp)
               	movsd	0x360(%rdi), %xmm14
               	movsd	%xmm14, 0x190(%rsp)
               	movsd	0x368(%rdi), %xmm14
               	movsd	%xmm14, 0x188(%rsp)
               	movsd	0x370(%rdi), %xmm14
               	movsd	%xmm14, 0x180(%rsp)
               	movsd	0x378(%rdi), %xmm14
               	movsd	%xmm14, 0x178(%rsp)
               	movsd	0x380(%rdi), %xmm14
               	movsd	%xmm14, 0x170(%rsp)
               	movsd	0x388(%rdi), %xmm14
               	movsd	%xmm14, 0x168(%rsp)
               	movsd	0x390(%rdi), %xmm14
               	movsd	%xmm14, 0x160(%rsp)
               	movsd	0x398(%rdi), %xmm14
               	movsd	%xmm14, 0x158(%rsp)
               	movsd	0x3a0(%rdi), %xmm14
               	movsd	%xmm14, 0x150(%rsp)
               	movsd	0x3a8(%rdi), %xmm14
               	movsd	%xmm14, 0x148(%rsp)
               	movsd	0x3b0(%rdi), %xmm14
               	movsd	%xmm14, 0x140(%rsp)
               	movsd	0x3b8(%rdi), %xmm14
               	movsd	%xmm14, 0x138(%rsp)
               	movsd	0x3c0(%rdi), %xmm14
               	movsd	%xmm14, 0x130(%rsp)
               	movsd	0x3c8(%rdi), %xmm14
               	movsd	%xmm14, 0x128(%rsp)
               	movsd	0x3d0(%rdi), %xmm14
               	movsd	%xmm14, 0x120(%rsp)
               	movsd	0x3d8(%rdi), %xmm14
               	movsd	%xmm14, 0x118(%rsp)
               	movsd	0x3e0(%rdi), %xmm14
               	movsd	%xmm14, 0x110(%rsp)
               	movsd	0x3e8(%rdi), %xmm14
               	movsd	%xmm14, 0x108(%rsp)
               	movsd	0x3f0(%rdi), %xmm14
               	movsd	%xmm14, 0x100(%rsp)
               	movsd	0x3f8(%rdi), %xmm14
               	movsd	%xmm14, 0xf8(%rsp)
               	movsd	0x400(%rdi), %xmm14
               	movsd	%xmm14, 0xf0(%rsp)
               	movsd	0x408(%rdi), %xmm14
               	movsd	%xmm14, 0xe8(%rsp)
               	movsd	0x410(%rdi), %xmm14
               	movsd	%xmm14, 0xe0(%rsp)
               	movsd	0x418(%rdi), %xmm14
               	movsd	%xmm14, 0xd8(%rsp)
               	movsd	0x420(%rdi), %xmm14
               	movsd	%xmm14, 0xd0(%rsp)
               	movsd	0x428(%rdi), %xmm14
               	movsd	%xmm14, 0xc8(%rsp)
               	movsd	0x430(%rdi), %xmm14
               	movsd	%xmm14, 0xc0(%rsp)
               	movsd	0x438(%rdi), %xmm14
               	movsd	%xmm14, 0xb8(%rsp)
               	movsd	0x440(%rdi), %xmm14
               	movsd	%xmm14, 0xb0(%rsp)
               	movsd	0x448(%rdi), %xmm14
               	movsd	%xmm14, 0xa8(%rsp)
               	movsd	0x450(%rdi), %xmm14
               	movsd	%xmm14, 0xa0(%rsp)
               	movsd	0x458(%rdi), %xmm14
               	movsd	%xmm14, 0x98(%rsp)
               	movsd	0x460(%rdi), %xmm14
               	movsd	%xmm14, 0x90(%rsp)
               	movsd	%xmm0, 0x10(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x18(%rsp)
               	movsd	0x80(%rsp), %xmm0
               	vaddsd	%xmm1, %xmm0, %xmm1
               	vaddsd	0x78(%rsp), %xmm1, %xmm1
               	vaddsd	0x70(%rsp), %xmm1, %xmm1
               	vaddsd	0x68(%rsp), %xmm1, %xmm1
               	vaddsd	0x60(%rsp), %xmm1, %xmm1
               	vaddsd	0x58(%rsp), %xmm1, %xmm1
               	vaddsd	0x50(%rsp), %xmm1, %xmm1
               	vaddsd	0x48(%rsp), %xmm1, %xmm1
               	vaddsd	0x40(%rsp), %xmm1, %xmm1
               	vaddsd	0x38(%rsp), %xmm1, %xmm1
               	vaddsd	0x30(%rsp), %xmm1, %xmm1
               	vaddsd	0x28(%rsp), %xmm1, %xmm1
               	vaddsd	0x20(%rsp), %xmm1, %xmm1
               	addsd	%xmm2, %xmm1
               	addsd	%xmm3, %xmm1
               	addsd	%xmm4, %xmm1
               	addsd	%xmm5, %xmm1
               	addsd	%xmm6, %xmm1
               	addsd	%xmm7, %xmm1
               	addsd	%xmm8, %xmm1
               	addsd	%xmm9, %xmm1
               	addsd	%xmm10, %xmm1
               	addsd	%xmm11, %xmm1
               	addsd	%xmm12, %xmm1
               	addsd	%xmm13, %xmm1
               	vaddsd	0x418(%rsp), %xmm1, %xmm1
               	vaddsd	0x410(%rsp), %xmm1, %xmm1
               	vaddsd	0x408(%rsp), %xmm1, %xmm1
               	vaddsd	0x400(%rsp), %xmm1, %xmm1
               	vaddsd	0x3f8(%rsp), %xmm1, %xmm1
               	vaddsd	0x3f0(%rsp), %xmm1, %xmm1
               	vaddsd	0x3e8(%rsp), %xmm1, %xmm1
               	vaddsd	0x3e0(%rsp), %xmm1, %xmm1
               	vaddsd	0x3d8(%rsp), %xmm1, %xmm1
               	vaddsd	0x3d0(%rsp), %xmm1, %xmm1
               	vaddsd	0x3c8(%rsp), %xmm1, %xmm1
               	vaddsd	0x3c0(%rsp), %xmm1, %xmm1
               	vaddsd	0x3b8(%rsp), %xmm1, %xmm1
               	vaddsd	0x3b0(%rsp), %xmm1, %xmm1
               	vaddsd	0x3a8(%rsp), %xmm1, %xmm1
               	vaddsd	0x3a0(%rsp), %xmm1, %xmm1
               	vaddsd	0x398(%rsp), %xmm1, %xmm1
               	vaddsd	0x390(%rsp), %xmm1, %xmm1
               	vaddsd	0x388(%rsp), %xmm1, %xmm1
               	vaddsd	0x380(%rsp), %xmm1, %xmm1
               	vaddsd	0x378(%rsp), %xmm1, %xmm1
               	vaddsd	0x370(%rsp), %xmm1, %xmm1
               	vaddsd	0x368(%rsp), %xmm1, %xmm1
               	vaddsd	0x360(%rsp), %xmm1, %xmm1
               	vaddsd	0x358(%rsp), %xmm1, %xmm1
               	vaddsd	0x350(%rsp), %xmm1, %xmm1
               	vaddsd	0x348(%rsp), %xmm1, %xmm1
               	vaddsd	0x340(%rsp), %xmm1, %xmm1
               	vaddsd	0x338(%rsp), %xmm1, %xmm1
               	vaddsd	0x330(%rsp), %xmm1, %xmm1
               	vaddsd	0x328(%rsp), %xmm1, %xmm1
               	vaddsd	0x320(%rsp), %xmm1, %xmm1
               	vaddsd	0x318(%rsp), %xmm1, %xmm1
               	vaddsd	0x310(%rsp), %xmm1, %xmm1
               	vaddsd	0x308(%rsp), %xmm1, %xmm1
               	vaddsd	0x300(%rsp), %xmm1, %xmm1
               	vaddsd	0x2f8(%rsp), %xmm1, %xmm1
               	vaddsd	0x2f0(%rsp), %xmm1, %xmm1
               	vaddsd	0x2e8(%rsp), %xmm1, %xmm1
               	vaddsd	0x2e0(%rsp), %xmm1, %xmm1
               	vaddsd	0x2d8(%rsp), %xmm1, %xmm1
               	vaddsd	0x2d0(%rsp), %xmm1, %xmm1
               	vaddsd	0x2c8(%rsp), %xmm1, %xmm1
               	vaddsd	0x2c0(%rsp), %xmm1, %xmm1
               	vaddsd	0x2b8(%rsp), %xmm1, %xmm1
               	vaddsd	0x2b0(%rsp), %xmm1, %xmm1
               	vaddsd	0x2a8(%rsp), %xmm1, %xmm1
               	vaddsd	0x2a0(%rsp), %xmm1, %xmm1
               	vaddsd	0x298(%rsp), %xmm1, %xmm1
               	vaddsd	0x290(%rsp), %xmm1, %xmm1
               	vaddsd	0x288(%rsp), %xmm1, %xmm1
               	vaddsd	0x280(%rsp), %xmm1, %xmm1
               	vaddsd	0x278(%rsp), %xmm1, %xmm1
               	vaddsd	0x270(%rsp), %xmm1, %xmm1
               	vaddsd	0x268(%rsp), %xmm1, %xmm1
               	vaddsd	0x260(%rsp), %xmm1, %xmm1
               	vaddsd	0x258(%rsp), %xmm1, %xmm1
               	vaddsd	0x250(%rsp), %xmm1, %xmm1
               	vaddsd	0x248(%rsp), %xmm1, %xmm1
               	vaddsd	0x240(%rsp), %xmm1, %xmm1
               	vaddsd	0x238(%rsp), %xmm1, %xmm1
               	vaddsd	0x230(%rsp), %xmm1, %xmm1
               	vaddsd	0x228(%rsp), %xmm1, %xmm1
               	vaddsd	0x220(%rsp), %xmm1, %xmm1
               	vaddsd	0x218(%rsp), %xmm1, %xmm1
               	vaddsd	0x210(%rsp), %xmm1, %xmm1
               	vaddsd	0x208(%rsp), %xmm1, %xmm1
               	vaddsd	0x200(%rsp), %xmm1, %xmm1
               	vaddsd	0x1f8(%rsp), %xmm1, %xmm1
               	vaddsd	0x1f0(%rsp), %xmm1, %xmm1
               	vaddsd	0x1e8(%rsp), %xmm1, %xmm1
               	vaddsd	0x1e0(%rsp), %xmm1, %xmm1
               	vaddsd	0x1d8(%rsp), %xmm1, %xmm1
               	vaddsd	0x1d0(%rsp), %xmm1, %xmm1
               	vaddsd	0x1c8(%rsp), %xmm1, %xmm1
               	vaddsd	0x1c0(%rsp), %xmm1, %xmm1
               	vaddsd	0x1b8(%rsp), %xmm1, %xmm1
               	vaddsd	0x1b0(%rsp), %xmm1, %xmm1
               	vaddsd	0x1a8(%rsp), %xmm1, %xmm1
               	vaddsd	0x1a0(%rsp), %xmm1, %xmm1
               	vaddsd	0x198(%rsp), %xmm1, %xmm1
               	vaddsd	0x190(%rsp), %xmm1, %xmm1
               	vaddsd	0x188(%rsp), %xmm1, %xmm1
               	vaddsd	0x180(%rsp), %xmm1, %xmm1
               	vaddsd	0x178(%rsp), %xmm1, %xmm1
               	vaddsd	0x170(%rsp), %xmm1, %xmm1
               	vaddsd	0x168(%rsp), %xmm1, %xmm1
               	vaddsd	0x160(%rsp), %xmm1, %xmm1
               	vaddsd	0x158(%rsp), %xmm1, %xmm1
               	vaddsd	0x150(%rsp), %xmm1, %xmm1
               	vaddsd	0x148(%rsp), %xmm1, %xmm1
               	vaddsd	0x140(%rsp), %xmm1, %xmm1
               	vaddsd	0x138(%rsp), %xmm1, %xmm1
               	vaddsd	0x130(%rsp), %xmm1, %xmm1
               	vaddsd	0x128(%rsp), %xmm1, %xmm1
               	vaddsd	0x120(%rsp), %xmm1, %xmm1
               	vaddsd	0x118(%rsp), %xmm1, %xmm1
               	vaddsd	0x110(%rsp), %xmm1, %xmm1
               	vaddsd	0x108(%rsp), %xmm1, %xmm1
               	vaddsd	0x100(%rsp), %xmm1, %xmm1
               	vaddsd	0xf8(%rsp), %xmm1, %xmm1
               	vaddsd	0xf0(%rsp), %xmm1, %xmm1
               	vaddsd	0xe8(%rsp), %xmm1, %xmm1
               	vaddsd	0xe0(%rsp), %xmm1, %xmm1
               	vaddsd	0xd8(%rsp), %xmm1, %xmm1
               	vaddsd	0xd0(%rsp), %xmm1, %xmm1
               	vaddsd	0xc8(%rsp), %xmm1, %xmm1
               	vaddsd	0xc0(%rsp), %xmm1, %xmm1
               	vaddsd	0xb8(%rsp), %xmm1, %xmm1
               	vaddsd	0xb0(%rsp), %xmm1, %xmm1
               	vaddsd	0xa8(%rsp), %xmm1, %xmm1
               	vaddsd	0xa0(%rsp), %xmm1, %xmm1
               	vaddsd	0x98(%rsp), %xmm1, %xmm1
               	vaddsd	0x90(%rsp), %xmm1, %xmm1
               	vmovq	%xmm0, %r11
               	movsd	0x88(%rsp), %xmm0
               	vpinsrq	$0x1, %r11, %xmm0, %xmm0
               	movups	0x10(%rsp), %xmm2
               	vaddpd	%xmm2, %xmm0, %xmm0
               	vpermilpd	$0x1, %xmm0, %xmm2 # xmm2 = xmm0[1,0]
               	vaddsd	%xmm1, %xmm2, %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	addq	$0x428, %rsp            # imm = 0x428
               	retq

<main>:
               	subq	$0x488, %rsp            # imm = 0x488
               	xorl	%eax, %eax
               	xorps	%xmm1, %xmm1
               	jmp	<addr>
               	addsd	%xmm0, %xmm1
               	incq	%rax
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x8d, %eax
               	jge	<addr>
               	leaq	0x18(%rsp), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, 0x18(%rsp,%rax,8)
               	testq	%rax, %rax
               	jne	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	movsd	%xmm1, 0x8(%rsp)
               	leaq	0x18(%rsp), %rdi
               	callq	<addr>
               	movsd	0x8(%rsp), %xmm1
               	xorl	%eax, %eax
               	vpermilpd	$0x0, %xmm0, %xmm2 # xmm2 = xmm0[0,0]
               	movsd	0x18(%rsp), %xmm3
               	vaddsd	<rip>, %xmm3, %xmm3
               	ucomisd	%xmm3, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	movsd	0x20(%rsp), %xmm2
               	vaddsd	<rip>, %xmm2, %xmm2
               	vaddsd	%xmm1, %xmm2, %xmm1
               	ucomisd	%xmm1, %xmm0
               	sete	%al
               	movzbq	%al, %rax
               	setnp	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	addq	$0x488, %rsp            # imm = 0x488
               	retq
